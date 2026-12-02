// Leitstand bridge: each VS Code window connects to the Leitstand app over a
// Unix socket that only this user can open (docs/COMPANION.md, "VS Code").
// The app raises the window itself; this side picks the tab and runs the
// few commands the device keys stand for. Nothing else is accepted.

import * as net from "node:net";
import * as os from "node:os";
import * as path from "node:path";
import * as vscode from "vscode";

const SOCKET = path.join(os.homedir(), ".leitstand", "bridge.sock");
const RETRY_MS = 3000;

/** Device keys and the VS Code commands behind them. A command whose
 * extension is not installed is skipped. */
const ACTIONS: Record<string, string[]> = {
  accept: ["claude-vscode.acceptProposedDiff", "antigravity.acceptAllChanges"],
  reject: ["claude-vscode.rejectProposedDiff", "antigravity.rejectAllChanges"],
  interrupt: ["antigravity.dynamic.interruptAgent"],
  new_claude: ["claude-vscode.editor.open"],
  new_gemini: ["antigravity.panel.focus", "antigravity.startNewConversation"],
  review: ["antigravity.panel.focus", "antigravity.startNewConversation"],
  // A4 once it holds the review: back to Gemini's panel, not a tab
  focus_gemini: ["antigravity.panel.focus"],
};

/** What the reviewer key (A4) asks of Gemini. Antigravity has no command
 * that takes a prompt, so it goes to the clipboard and the user pastes it.
 * German, because Aaron reads the answer. */
const REVIEW_PROMPT = `Prüfe die Änderungen auf diesem Branch, bevor sie nach main gehen. Ändere selbst nichts.

1. Lies \`git diff main...HEAD\` und \`git diff\` (noch nicht committet). Lies AGENTS.md bzw. CLAUDE.md für die Regeln des Repos.
2. Melde nur echte Probleme: Fehler, Sicherheitslücken, fehlende oder falsche Tests, Verstöße gegen die Regeln des Repos. Keine Stilfragen.
3. Pro Fund: Datei und Zeile, was falsch ist, warum, und ein Vorschlag.
4. Erkläre zum Schluss in drei Sätzen, was die Änderung insgesamt macht, so dass ich sie verstehe.`;

/** VS Code names its editor groups by position, up to eight. */
const FOCUS_GROUP = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh", "Eighth"].map(
  (n) => `workbench.action.focus${n}EditorGroup`,
);

type Request = { id: number; cmd: "show"; label: string } | { id: number; cmd: "run"; action: string };

let socket: net.Socket | undefined;
let retry: NodeJS.Timeout | undefined;
let stopped = false;
let status: vscode.StatusBarItem;

export function activate(context: vscode.ExtensionContext): void {
  status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 0);
  status.text = "$(circle-filled) Leitstand";
  status.tooltip = "Mit dem Leitstand verbunden";
  context.subscriptions.push(
    status,
    vscode.window.onDidChangeWindowState((s) => send({ evt: "focus", focused: s.focused })),
    vscode.workspace.onDidChangeWorkspaceFolders(() => send(hello())),
    { dispose: stop },
  );
  connect();
}

export function deactivate(): void {
  stop();
}

function stop(): void {
  stopped = true;
  clearTimeout(retry);
  socket?.destroy();
}

function hello(): object {
  return {
    hello: "vscode",
    version: "0.2.0",
    // The name VS Code puts in the window title, the app finds windows by it
    workspace: vscode.workspace.name ?? "",
    folders: (vscode.workspace.workspaceFolders ?? []).map((f) => f.uri.fsPath),
    focused: vscode.window.state.focused,
  };
}

function send(msg: object): void {
  if (socket && !socket.destroyed) socket.write(JSON.stringify(msg) + "\n");
}

function connect(): void {
  if (stopped) return;
  const s = net.createConnection(SOCKET);
  let buffer = "";
  s.setEncoding("utf8");
  s.on("connect", () => {
    socket = s;
    status.show();
    send(hello());
  });
  s.on("data", (chunk: string) => {
    buffer += chunk;
    let i: number;
    while ((i = buffer.indexOf("\n")) >= 0) {
      const line = buffer.slice(0, i);
      buffer = buffer.slice(i + 1);
      void handle(line);
    }
  });
  // The app is not running (yet): try again quietly
  s.on("error", () => undefined);
  s.on("close", () => {
    if (socket === s) socket = undefined;
    status.hide();
    if (!stopped) retry = setTimeout(connect, RETRY_MS);
  });
}

async function handle(line: string): Promise<void> {
  let req: Request;
  try {
    req = JSON.parse(line);
  } catch {
    return;
  }
  let ok = false;
  try {
    if (req.cmd === "show") ok = await show(req.label);
    else if (req.cmd === "run") ok = await run(req.action);
  } catch {
    ok = false;
  }
  send({ id: req.id, ok });
}

/** Brings the tab or terminal named `label` to the front of its window. */
async function show(label: string): Promise<boolean> {
  for (const group of vscode.window.tabGroups.all) {
    const index = group.tabs.findIndex((t) => t.label === label);
    if (index < 0) continue;
    const focus = FOCUS_GROUP[group.viewColumn - 1];
    if (focus) await vscode.commands.executeCommand(focus);
    await vscode.commands.executeCommand("workbench.action.openEditorAtIndex", index);
    return vscode.window.tabGroups.activeTabGroup.activeTab?.label === label;
  }
  // Claude Code or the Gemini CLI in a terminal
  const terminal = vscode.window.terminals.find((t) => t.name === label);
  if (terminal) {
    terminal.show(false);
    return true;
  }
  return false;
}

async function run(action: string): Promise<boolean> {
  const wanted = ACTIONS[action];
  if (!wanted) return false;
  if (action === "review") {
    await vscode.env.clipboard.writeText(REVIEW_PROMPT);
    void vscode.window.showInformationMessage("Leitstand: Prüfauftrag liegt in der Zwischenablage. Im Gemini-Chat Cmd+V und Enter.");
  }
  const known = new Set(await vscode.commands.getCommands(true));
  let ran = false;
  for (const id of wanted.filter((c) => known.has(c))) {
    // Without a proposed change a command may fail; the other still runs
    try {
      await vscode.commands.executeCommand(id);
      ran = true;
    } catch {
      /* nothing to accept here */
    }
  }
  return ran;
}
