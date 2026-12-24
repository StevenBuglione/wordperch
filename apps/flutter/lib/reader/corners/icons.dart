import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';

abstract final class CornerIcons {
  static const close = Icons.close, more = Icons.more_horiz;
  static const bookmark = Icons.bookmark_border;
  static const ask = Icons.chat_bubble_outline, talk = Icons.graphic_eq;
  static const xray = Icons.center_focus_strong, contents = Icons.list;
  static const find = Icons.search, places = Icons.bookmark_border;
  static const themes = Icons.text_fields, aloud = Icons.volume_up_outlined;
  static const pauses = Icons.pause, voice = Icons.record_voice_over_outlined;
  static const sleep = Icons.bedtime_outlined,
      music = Icons.music_note_outlined;
  static const notebook = Icons.edit_note, about = Icons.info_outline;
}

extension CornerView on ReadingWay {
  static const order = [ReadingWay.focus, ReadingWay.listen, ReadingWay.page];

  IconData get mark => switch (this) {
    ReadingWay.focus => Icons.center_focus_strong_outlined,
    ReadingWay.listen => Icons.headphones,
    ReadingWay.page => Icons.menu_book_outlined,
  };

  String named(ReaderStrings words) => switch (this) {
    ReadingWay.focus => words.settingsFocus,
    ReadingWay.listen => words.settingsListen,
    ReadingWay.page => words.settingsPage,
  };
}

class CornerMark extends StatelessWidget {
  const CornerMark(this.icon, {this.size = 21, this.color, super.key});
  final IconData icon;
  final double size;
  final Color? color;

  @override
  Widget build(BuildContext context) => Center(
    child: WpGlyph(icon, size: size, color: color),
  );
}

class CornerBookmark extends StatelessWidget {
  const CornerBookmark({required this.set, super.key});
  final bool set;

  @override
  Widget build(BuildContext context) => AnimatedSwitcher(
    duration: motion(context, 180),
    switchInCurve: Curves.easeOutBack,
    transitionBuilder: (child, shown) => ScaleTransition(
      scale: Tween(begin: .7, end: 1.0).animate(shown),
      child: FadeTransition(opacity: shown, child: child),
    ),
    child: set
        ? Center(
            key: const ValueKey(true),
            child: CustomPaint(
              size: const Size.square(21),
              painter: _Filled(
                Tones.of(context) == Tones.paper
                    ? const Color(0xffe0261b)
                    : const Color(0xffff453a),
              ),
            ),
          )
        : CornerMark(
            CornerIcons.bookmark,
            key: const ValueKey(false),
            color: Tones.of(context).ink,
          ),
  );
}

class _Filled extends CustomPainter {
  const _Filled(this.ink);
  final Color ink;
  static final _shape = decodeVector(const [
    'M17 3a2 2 0 0 1 2 2v15a1 1 0 0 1-1.496.868l-4.512-2.578a2 2 0 0 0-1.984 0l-4.512 2.578A1 1 0 0 1 5 20V5a2 2 0 0 1 2-2z',
  ]);

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24, size.height / 24);
    canvas.drawPath(_shape, Paint()..color = ink);
    WpSymbol.bookmark.paint(canvas, const Size.square(24), ink);
  }

  @override
  bool shouldRepaint(_Filled old) => old.ink != ink;
}
