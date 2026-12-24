import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../../ui/symbol_view.dart';
import '../../ui/wp_glyph.dart';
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

  WpSymbol get mark => switch (this) {
    ReadingWay.focus => WpSymbol.viewFocus,
    ReadingWay.listen => WpSymbol.viewListen,
    ReadingWay.page => WpSymbol.viewPage,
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

class CornerSymbol extends StatelessWidget {
  const CornerSymbol(this.symbol, {this.color, super.key});
  final WpSymbol symbol;
  final Color? color;

  static const size = 22.0;

  @override
  Widget build(BuildContext context) =>
      SymbolView(symbol, size: size, color: color ?? Tones.of(context).ink);
}

class CornerBookmark extends StatelessWidget {
  const CornerBookmark({required this.set, super.key});
  final bool set;

  static const _day = Color(0xffe0261b), _night = Color(0xffff453a);

  @override
  Widget build(BuildContext context) => CornerSymbol(
    set ? WpSymbol.bookmarkFilled : WpSymbol.bookmark,
    color: !set
        ? null
        : Tones.of(context) == Tones.paper
        ? _day
        : _night,
  );
}
