// Leitstand keycaps: flat caps in the style of the Roccat Vulcan, black top
// with a shine-through legend, for MX-style stems (Titan switches).
//
// Printed face-down with one filament change, no multi-material printer:
//   1. The first layers (BLACK thick) print in black. The legend is a hole
//      through them, so it reads as an engraving on the top face.
//   2. Filament change (M600) at BLACK, the rest prints in natural
//      (translucent white) filament: roof, walls and stem.
// The natural roof shows white in the legend when the LED is off and glows
// in the LED colour when it is on. The translucent walls glow too, like the
// floating keys on the Vulcan. Letter islands (inside A, P, 4, 6) sit on the
// natural roof, so nothing falls out. Because the stem is translucent as well,
// the legend can sit in the centre.
//
// Usage:
//   mode = "panel"  preview of all 14 caps in the device layout (default)
//   mode = "print"  all 14 caps face-down for one print
//   mode = "single" one cap, pick it with `key`
//   openscad -D 'mode="print"' -o keycaps-print.stl keycaps.scad

use <../../tools/font/JetBrainsMonoNL-Medium.ttf>

mode = "panel";
key = "A1";

/* [Cap] */
BASE = 17.8;      // footprint at the bottom
TOP = 16.6;       // flat top face, nearly straight sides like the Vulcan caps
HEIGHT = 4.6;     // total height of the cap body without the stem
R_BASE = 1.6;     // corner radius at the bottom
R_TOP = 2.0;      // corner radius at the top
WALL = 1.2;
ROOF = 2.0;       // top thickness: BLACK plus the natural part below
BLACK = 0.8;      // four black layers at 0.2 mm; change filament above this

/* [Stem] */
STEM_D = 5.6;
STEM_LEN = 4.0;      // from the underside of the roof, sticks out below the skirt
CROSS_LONG = 4.1;    // MX cross 4.0 mm plus play for FDM
CROSS_WIDE = 1.35;   // MX cross 1.17..1.31 mm plus play

/* [Legend] */
FONT = "JetBrains Mono NL:style=Medium";  // same font as on the display
TEXT_SIZE = 5.6;     // letters about 4.1 mm high, 4.6 mm with BOLDEN
BOLDEN = 0.25;       // thickens the strokes so the holes print with a 0.4 mm nozzle
ICON = 5.6;          // icon box
STROKE = 1.0;        // icon line width, close to the bolded font

$fn = 48;

// Print layout starts here, so the plate sits in the middle of a 256 mm bed
// (Bambu Lab P1S) and slicers keep the two colour parts aligned.
PLATE_ORIGIN = [95, 161, 0];

// Layout as built (docs/FIRMWARE.md, section 3), seen from the top.
// [label, glow colour for the preview, x, y]
AGENT_COLORS = ["#3b82f6", "#a855f7", "#f97316", "#ec4899"];
PROJECT_COLOR = "#22c55e";
CAPS = [
  ["A1", AGENT_COLORS[0], 0, 0],      ["A2", AGENT_COLORS[1], 24, 0],
  ["A3", AGENT_COLORS[2], 0, -20],    ["A4", AGENT_COLORS[3], 24, -20],
  ["P1", PROJECT_COLOR, 52, 0],       ["P2", PROJECT_COLOR, 72, 0],   ["P3", PROJECT_COLOR, 92, 0],
  ["P4", PROJECT_COLOR, 52, -20],     ["P5", PROJECT_COLOR, 72, -20], ["P6", PROJECT_COLOR, 92, -20],
  ["confirm", "#22c55e", 0, -46],     ["pause", "#eab308", 30, -46],
  ["cancel", "#ef4444", 60, -46],     ["model", "#3b82f6", 92, -46],
];

// --- 2D shapes ---

module rounded_square(size, r) {
  offset(r) square(size - 2 * r, center = true);
}

// A line with round ends, the building block of all icons
module stroke(a, b, w = STROKE) {
  hull() {
    translate(a) circle(d = w);
    translate(b) circle(d = w);
  }
}

module polyline(points, w = STROKE) {
  for (i = [0 : len(points) - 2]) stroke(points[i], points[i + 1], w);
}

module sparkle(r, at, k = 0.22) {  // k: waist of the star, wider prints better when small
  translate(at)
    polygon([[0, r], [k * r, k * r], [r, 0], [k * r, -k * r],
             [0, -r], [-k * r, -k * r], [-r, 0], [-k * r, k * r]]);
}

// Icons drawn with the same weight as the bolded font, centred on the origin
module icon(name) {
  s = ICON / 2;
  if (name == "confirm") {
    polyline([[-0.95 * s, 0.05 * s], [-0.3 * s, -0.65 * s], [0.95 * s, 0.75 * s]]);
  } else if (name == "pause") {
    stroke([-0.42 * s, -0.8 * s], [-0.42 * s, 0.8 * s], STROKE * 1.15);
    stroke([0.42 * s, -0.8 * s], [0.42 * s, 0.8 * s], STROKE * 1.15);
  } else if (name == "cancel") {
    stroke([-0.72 * s, -0.72 * s], [0.72 * s, 0.72 * s]);
    stroke([-0.72 * s, 0.72 * s], [0.72 * s, -0.72 * s]);
  } else if (name == "model") {
    // Four-point spark for the AI model, plus a small one beside it
    sparkle(0.9 * s, [-0.18 * s, -0.18 * s]);
    sparkle(0.5 * s, [0.75 * s, 0.75 * s], 0.32);
  }
}

module legend(label) {
  if (len(label) == 2) {
    offset(r = BOLDEN)
      text(label, size = TEXT_SIZE, font = FONT, halign = "center", valign = "center");
  } else {
    icon(label);
  }
}

// --- 3D cap, upright, top face at z = HEIGHT ---

module outer_body() {
  hull() {
    linear_extrude(0.01) rounded_square(BASE, R_BASE);
    translate([0, 0, HEIGHT - 0.01]) linear_extrude(0.01) rounded_square(TOP, R_TOP);
  }
}

module cavity() {
  hull() {
    translate([0, 0, -0.01]) linear_extrude(0.01) rounded_square(BASE - 2 * WALL, R_BASE - 0.6);
    translate([0, 0, HEIGHT - ROOF - 0.01]) linear_extrude(0.01) rounded_square(TOP - 2 * WALL, R_TOP - 0.6);
  }
}

module stem() {
  roof_bottom = HEIGHT - ROOF;
  difference() {
    translate([0, 0, roof_bottom - STEM_LEN]) cylinder(d = STEM_D, h = STEM_LEN + 0.01);
    translate([0, 0, roof_bottom - STEM_LEN - 0.01]) linear_extrude(STEM_LEN) {
      square([CROSS_LONG, CROSS_WIDE], center = true);
      square([CROSS_WIDE, CROSS_LONG], center = true);
    }
  }
}

// The legend: an engraving through the black layers down to the natural roof
module legend_cut(label) {
  translate([0, 0, HEIGHT - BLACK]) linear_extrude(BLACK + 0.1) legend(label);
}

module cap(label) {
  difference() {
    outer_body();
    cavity();
    legend_cut(label);
  }
  stem();
}

// One colour of a cap: the black top slab or the natural rest
module cap_part(label, black) {
  slab = [-20, -20, HEIGHT - BLACK];
  if (black) {
    intersection() { cap(label); translate(slab) cube([40, 40, BLACK + 1]); }
  } else {
    difference() { cap(label); translate(slab) cube([40, 40, BLACK + 1]); }
  }
}

// Preview: black top, translucent body, legend lit in its LED colour
module cap_preview(label, glow) {
  color("#111214") difference() {
    intersection() {
      outer_body();
      translate([-20, -20, HEIGHT - BLACK]) cube([40, 40, BLACK + 1]);
    }
    legend_cut(label);
  }
  color("#d9d6cc") intersection() {
    outer_body();
    translate([-20, -20, -1]) cube([40, 40, HEIGHT - BLACK + 1]);
  }
  color(glow) translate([0, 0, HEIGHT - BLACK]) linear_extrude(0.05) legend(label);
}

// --- Modes ---

if (mode == "panel") {
  // Olive plate like the printed case, the caps float above it as on the Vulcan
  color("#6b7a5a") translate([46, -23, -5]) cube([128, 82, 3], center = true);
  for (c = CAPS) translate([c[2], c[3], 0]) cap_preview(c[0], c[1]);
} else if (mode == "print") {
  // Face-down on the bed, 4 per row, 22 mm apart
  for (i = [0 : len(CAPS) - 1])
    translate(PLATE_ORIGIN + [(i % 4) * 22, -floor(i / 4) * 22, HEIGHT])
      rotate([180, 0, 0]) cap(CAPS[i][0]);
} else if (mode == "print_black" || mode == "print_natural") {
  // The same plate split by colour, for slicers that assign a filament per
  // part (Bambu Studio with AMS): black is the top slab with the legend.
  for (i = [0 : len(CAPS) - 1])
    translate(PLATE_ORIGIN + [(i % 4) * 22, -floor(i / 4) * 22, HEIGHT])
      rotate([180, 0, 0]) cap_part(CAPS[i][0], mode == "print_black");
} else {
  cap(key);
}
