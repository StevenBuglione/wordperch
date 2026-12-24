import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/wp_glyph.dart';
import 'pieces.dart';

const _marks = {
  ReadingWay.focus: Icons.center_focus_strong_outlined,
  ReadingWay.listen: Icons.headphones,
  ReadingWay.page: Icons.menu_book,
};

class HoldToChoose extends StatelessWidget {
  const HoldToChoose({
    required this.label,
    this.way = ReadingWay.page,
    this.width,
    this.height = 50,
    super.key,
  });
  final String label;
  final ReadingWay way;
  final double? width;
  final double height;

  Future<void> _choose(BuildContext context) => showGlassMenu<ReadingWay>(
    context,
    dismiss: 'Close',
    origin: AlignmentDirectional.topCenter,
    width: 220,
    items: [
      for (final MapEntry(:key, :value) in _marks.entries)
        GlassMenuItem(key, key.label, value, checked: key == way),
    ],
  );

  @override
  Widget build(BuildContext context) => Builder(
    builder: (context) => ResumeButton(
      label,
      icon: _marks[way],
      width: width,
      height: height,
      hold: () => _choose(context),
    ),
  );
}

class ResumeAndOther extends StatelessWidget {
  const ResumeAndOther(this.label, {this.way = ReadingWay.page, super.key});
  final String label;
  final ReadingWay way;

  @override
  Widget build(BuildContext context) {
    final other = way == ReadingWay.listen
        ? ReadingWay.page
        : ReadingWay.listen;
    return Row(
      spacing: 10,
      children: [
        Expanded(
          child: HoldToChoose(label: label, way: way, width: double.infinity),
        ),
        Press(
          other.label,
          () {},
          Container(
            width: 50,
            height: 50,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: Tones.of(context).ink.withValues(alpha: .16),
            ),
            child: WpGlyph(_marks[other]!, color: Tones.of(context).ink),
          ),
          grow: false,
        ),
      ],
    );
  }
}
