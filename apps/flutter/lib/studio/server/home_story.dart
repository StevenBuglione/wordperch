import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/perch/palette.dart';
import '../../reader/perch/pieces.dart';
import '../../ui/wp_glyph.dart';
import 'facts.dart';
import 'word_perch.dart';
import 'words.dart';

class ServerHomeB extends StatelessWidget {
  const ServerHomeB(this.facts, {super.key});
  final HomeFacts facts;

  static const edge = 24.0;

  static Color ground(PerchPalette palette) =>
      palette.dark ? const Color(0xff12100e) : const Color(0xfff6f1e6);

  static Color ink(PerchPalette palette) =>
      palette.dark ? const Color(0xfff6f0e4) : const Color(0xff1d1915);

  static TextStyle _book(double size, Color color, {double height = 1.4}) =>
      type(size, book: true, color: color, height: height);

  String get _note => switch (facts.state) {
    HomeState.fine when facts.late =>
      'Backed up last night, and it will do so again tonight. Nothing needs '
          'you.',
    HomeState.fine =>
      'Backed up last night at 3:10. Nothing is broken and nothing needs you.',
    HomeState.update =>
      'WordPerch ${facts.newer} has arrived. Your server is fine as it is, '
          'so there’s no hurry.',
    _ => homeWords(facts).note,
  };

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    final color = ink(palette);
    final edges = MediaQuery.paddingOf(context);
    final words = homeWords(facts);
    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: palette.dark
          ? SystemUiOverlayStyle.light
          : SystemUiOverlayStyle.dark,
      child: ColoredBox(
        color: ground(palette),
        child: Stack(
          children: [
            Positioned.fill(
              child: ListView(
                padding: EdgeInsets.fromLTRB(
                  edge,
                  edges.top,
                  edge,
                  edges.bottom + 24,
                ),
                children: [
                  _name(color),
                  const SizedBox(height: 10),
                  WordPerchLine(
                    facts,
                    palette: palette,
                    style: type(
                      60,
                      book: true,
                      weight: FontWeight.w500,
                      tracking: -1.6,
                      color: color,
                    ),
                  ),
                  Text(_note, style: _book(20, color.withValues(alpha: .78))),
                  if (words.action case final action?) ...[
                    const SizedBox(height: 18),
                    PerchButton(action, () {}),
                  ],
                  if (words.later case final later?)
                    Center(child: PerchLink(later, () {})),
                  SizedBox(height: words.action == null ? 24 : 6),
                  for (final (name, value) in _contents)
                    _entry(context, name, value, color),
                ],
              ),
            ),
            Positioned(
              top: edges.top,
              right: 16,
              child: FloatingControls(
                child: GlassSurface(
                  child: circle(
                    'Close',
                    Icons.close_rounded,
                    () {},
                    flat: true,
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  List<(String, String)> get _contents => [
    ('People', peopleWords(facts)),
    ('Libraries', libraryWords(facts)),
    (
      'Backups',
      switch (facts.state) {
        HomeState.trouble => 'Thursday night',
        HomeState.fresh => 'First one tonight',
        _ => 'Last night',
      },
    ),
    ('Plugins', facts.gifts.isEmpty ? 'None yet' : '${facts.gifts.length}'),
    ('Updates', updateWords(facts)),
    if (facts.gifts.contains(Gift.music)) ('Music', '2 folders'),
    ('Problems', facts.problems == 0 ? 'None' : '${facts.problems}'),
    ('Advanced', 'Tools and details'),
  ];

  Widget _entry(BuildContext context, String name, String value, Color color) {
    final roomy = MediaQuery.textScalerOf(context).scale(20) <= 27;
    final title = Text(
      name,
      style: type(21, book: true, weight: FontWeight.w600, color: color),
    );
    final fact = Text(value, style: _book(19, color.withValues(alpha: .78)));
    return Press(
      '$name, $value',
      () {},
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 46),
        child: roomy
            ? Row(
                children: [
                  title,
                  Expanded(
                    child: CustomPaint(
                      size: const Size(double.infinity, 20),
                      painter: LeaderDots(color.withValues(alpha: .42)),
                    ),
                  ),
                  fact,
                ],
              )
            : Padding(
                padding: const EdgeInsets.symmetric(vertical: 8),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [title, fact],
                ),
              ),
      ),
      radius: 0,
    );
  }

  Widget _name(Color color) => Padding(
    padding: const EdgeInsets.only(right: 56),
    child: Align(
      alignment: Alignment.centerLeft,
      child: Press(
        '${facts.name}. Change the name',
        () {},
        SizedBox(
          height: 44,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Flexible(
                child: Text(
                  facts.name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: _book(19, color).copyWith(fontStyle: FontStyle.italic),
                ),
              ),
              const SizedBox(width: 7),
              WpGlyph(
                Icons.edit_outlined,
                size: 15,
                color: color.withValues(alpha: .62),
              ),
            ],
          ),
        ),
      ),
    ),
  );
}

class LeaderDots extends CustomPainter {
  const LeaderDots(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()..color = color;
    for (var x = size.width - 8; x > 6; x -= 7) {
      canvas.drawCircle(Offset(x, size.height * .82), 1, paint);
    }
  }

  @override
  bool shouldRepaint(LeaderDots old) => old.color != color;
}
