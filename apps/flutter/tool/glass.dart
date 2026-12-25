import 'dart:io';

const pane = 'lib/ui/glass_';
const recipes = <String, List<String>>{
  'ShaderMaskLayer': ['lib/ui/clear_top.dart', 'lib/ui/glass_layer.dart'],
  'BackdropFilter': [pane, 'lib/ui/page_blur.dart'],
  'BackdropFilterLayer': [pane],
  'ImageFilter.shader': [pane],
  'GlassLook.': [
    pane,
    'lib/ui/growing_glass.dart',
    'lib/ui/phone_tabs.dart',
    'lib/ui/couch/glass.dart',
  ],
  'GlassPane(': [
    pane,
    'lib/ui/growing_glass.dart',
    'lib/ui/phone_tabs.dart',
    'lib/reader/corners/view_button.dart',
  ],
  'ImageFilter.blur': [
    pane,
    'lib/ui/backdrop_strip.dart',
    'lib/ui/page_blur.dart',
    'lib/ui/cover_light.dart',
    'lib/ui/couch/glow_picture.dart',
    'lib/ui/cards/page.dart',
    'lib/ui/cards/lift_page.dart',
    'lib/reader/focus/chapter_turn.dart',
  ],
};
const skipped = ['lib/experiments/'];

bool names(String line, String recipe) {
  var at = line.indexOf(recipe);
  while (at >= 0) {
    final before = at == 0 ? ' ' : line[at - 1];
    final end = at + recipe.length;
    final after = end >= line.length ? ' ' : line[end];
    final whole =
        RegExp(r'\W$').hasMatch(recipe) || !RegExp(r'\w').hasMatch(after);
    if (whole && !RegExp(r'\w').hasMatch(before)) return true;
    at = line.indexOf(recipe, at + 1);
  }
  return false;
}

List<String> violations(String path, String text) => [
  for (final (row, line) in text.split('\n').indexed)
    for (final MapEntry(key: recipe, value: owners) in recipes.entries)
      if (!owners.any(path.startsWith) && names(line, recipe))
        '$path:${row + 1} uses $recipe',
];

List<String> flips(String path, String text) => [
  for (final (row, line) in text.split('\n').indexed)
    if (line.contains('OPENGLES')) '$path:${row + 1} ${line.trim()}',
];

void main() {
  final flipped = [
    for (final file in Directory('shaders').listSync().whereType<File>())
      if (file.path.endsWith('.frag'))
        ...flips(file.path, file.readAsStringSync()),
  ];
  if (flipped.isNotEmpty) {
    stderr.writeln(
      'Flutter already turns the page over for OpenGL. A shader that does it '
      'too shows the page upside down on some Android phones.\n'
      '${flipped.join('\n')}',
    );
    exitCode = 1;
    return;
  }
  final found = <String>[];
  for (final file in Directory(
    'lib',
  ).listSync(recursive: true).whereType<File>()) {
    final path = file.path;
    if (!path.endsWith('.dart') || skipped.any(path.startsWith)) continue;
    found.addAll(violations(path, file.readAsStringSync()));
  }
  if (found.isNotEmpty) {
    stderr.writeln(
      'The app has one glass and one fade behind the clock. Use GlassSurface '
      'or ClearTop, or change lib/ui/glass_look.dart or lib/ui/clear_top.dart '
      'for every page at once.\n${found.join('\n')}',
    );
    exitCode = 1;
    return;
  }
  stdout.writeln('One glass and one fade, used everywhere.');
}
