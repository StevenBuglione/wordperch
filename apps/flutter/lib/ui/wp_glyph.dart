import 'package:material_ui/material_ui.dart';

import 'tones.dart';
import 'wp_symbol.dart';

class WpGlyph extends Icon {
  const WpGlyph(
    super.icon, {
    super.key,
    super.size,
    super.color,
    super.semanticLabel,
    super.textDirection,
  });

  @override
  Widget build(BuildContext context) {
    final symbol = symbols[icon];
    final tint = color == null ? null : Tones.of(context).resolve(color!);
    if (symbol == null) {
      return Icon(
        icon,
        size: size,
        color: tint,
        semanticLabel: semanticLabel,
        textDirection: textDirection,
      );
    }
    final theme = IconTheme.of(context);
    final dimension = size ?? theme.size ?? 24;
    final ink = tint ?? theme.color ?? Colors.black;
    final rtl =
        icon!.matchTextDirection &&
        (textDirection ?? Directionality.of(context)) == TextDirection.rtl;
    return Semantics(
      label: semanticLabel,
      child: Center(
        widthFactor: 1,
        heightFactor: 1,
        child: SizedBox.square(
          dimension: dimension,
          child: CustomPaint(
            painter: _GlyphPainter(
              symbol,
              ink.withValues(alpha: ink.a * (theme.opacity ?? 1)),
              rtl,
            ),
          ),
        ),
      ),
    );
  }

  static final symbols = <IconData, WpSymbol>{
    Icons.accessibility_new: WpSymbol.accessibility,
    Icons.arrow_downward: WpSymbol.arrowDown,
    Icons.arrow_back: WpSymbol.arrowLeft,
    Icons.arrow_forward: WpSymbol.arrowRight,
    Icons.arrow_upward: WpSymbol.arrowUp,
    Icons.send: WpSymbol.arrowUp,
    Icons.send_outlined: WpSymbol.arrowUp,
    Icons.graphic_eq: WpSymbol.audioLines,
    Icons.notifications_none: WpSymbol.bell,
    Icons.notifications_none_rounded: WpSymbol.bell,
    Icons.notifications_outlined: WpSymbol.bell,
    Icons.book_outlined: WpSymbol.book,
    Icons.book: WpSymbol.book,
    Icons.menu_book: WpSymbol.bookOpen,
    Icons.menu_book_outlined: WpSymbol.bookOpen,
    Icons.menu_book_rounded: WpSymbol.bookOpen,
    Icons.local_library_outlined: WpSymbol.bookOpen,
    Icons.bookmark_border: WpSymbol.bookmark,
    Icons.bookmark: WpSymbol.bookmark,
    Icons.bookmark_add_outlined: WpSymbol.bookmarkPlus,
    Icons.check: WpSymbol.check,
    Icons.check_rounded: WpSymbol.check,
    Icons.done: WpSymbol.check,
    Icons.expand_more: WpSymbol.chevronDown,
    Icons.expand_more_rounded: WpSymbol.chevronDown,
    Icons.keyboard_arrow_down: WpSymbol.chevronDown,
    Icons.keyboard_arrow_down_rounded: WpSymbol.chevronDown,
    Icons.keyboard_arrow_up: WpSymbol.chevronUp,
    Icons.chevron_left: WpSymbol.chevronLeft,
    Icons.arrow_back_ios_new: WpSymbol.chevronLeft,
    Icons.chevron_right: WpSymbol.chevronRight,
    Icons.arrow_forward_ios: WpSymbol.chevronRight,
    Icons.error_outline: WpSymbol.circleAlert,
    Icons.warning_amber_outlined: WpSymbol.circleAlert,
    Icons.checklist: WpSymbol.circleCheck,
    Icons.check_circle_outline: WpSymbol.circleCheck,
    Icons.check_circle_outlined: WpSymbol.circleCheck,
    Icons.help_outline: WpSymbol.circleQuestionMark,
    Icons.quiz_outlined: WpSymbol.circleQuestionMark,
    Icons.cloud_off: WpSymbol.cloudOff,
    Icons.content_copy: WpSymbol.copy,
    Icons.download: WpSymbol.download,
    Icons.download_outlined: WpSymbol.download,
    Icons.file_download_outlined: WpSymbol.download,
    Icons.more_horiz: WpSymbol.ellipsis,
    Icons.open_in_new: WpSymbol.externalLink,
    Icons.visibility_outlined: WpSymbol.eye,
    Icons.drag_indicator: WpSymbol.gripVertical,
    Icons.headphones: WpSymbol.headphones,
    Icons.headphones_outlined: WpSymbol.headphones,
    Icons.highlight_outlined: WpSymbol.highlighter,
    Icons.highlight: WpSymbol.highlighter,
    Icons.history: WpSymbol.history,
    Icons.restore: WpSymbol.history,
    Icons.hourglass_empty: WpSymbol.hourglass,
    Icons.home_outlined: WpSymbol.house,
    Icons.info_outline: WpSymbol.info,
    Icons.table_chart_outlined: WpSymbol.layoutGrid,
    Icons.grid_view: WpSymbol.layoutGrid,
    Icons.grid_view_outlined: WpSymbol.layoutGrid,
    Icons.library_books_outlined: WpSymbol.library,
    Icons.auto_stories_outlined: WpSymbol.library,
    Icons.collections_bookmark_outlined: WpSymbol.libraryBig,
    Icons.lightbulb_outline: WpSymbol.lightbulb,
    Icons.tips_and_updates_outlined: WpSymbol.lightbulb,
    Icons.link: WpSymbol.link,
    Icons.list: WpSymbol.list,
    Icons.format_list_bulleted: WpSymbol.list,
    Icons.view_list: WpSymbol.list,
    Icons.incomplete_circle: WpSymbol.loaderCircle,
    Icons.lock_outline: WpSymbol.lock,
    Icons.location_on_outlined: WpSymbol.mapPin,
    Icons.place_outlined: WpSymbol.mapPin,
    Icons.chat_bubble_outline: WpSymbol.messageCircle,
    Icons.chat_bubble_outline_rounded: WpSymbol.messageCircle,
    Icons.forum_outlined: WpSymbol.messageCircle,
    Icons.mic: WpSymbol.mic,
    Icons.mic_none: WpSymbol.mic,
    Icons.mic_none_rounded: WpSymbol.mic,
    Icons.mic_outlined: WpSymbol.mic,
    Icons.mic_off: WpSymbol.micOff,
    Icons.mic_off_outlined: WpSymbol.micOff,
    Icons.record_voice_over_outlined: WpSymbol.speech,
    Icons.remove: WpSymbol.minus,
    Icons.phonelink: WpSymbol.monitorSmartphone,
    Icons.devices: WpSymbol.monitorSmartphone,
    Icons.devices_outlined: WpSymbol.monitorSmartphone,
    Icons.edit_note: WpSymbol.notebookPen,
    Icons.edit_note_outlined: WpSymbol.notebookPen,
    Icons.edit_note_rounded: WpSymbol.notebookPen,
    Icons.note_alt_outlined: WpSymbol.notebookPen,
    Icons.pause: WpSymbol.pause,
    Icons.pause_rounded: WpSymbol.pause,
    Icons.edit_outlined: WpSymbol.penLine,
    Icons.edit: WpSymbol.penLine,
    Icons.edit_square: WpSymbol.compose,
    Icons.play_arrow_outlined: WpSymbol.play,
    Icons.power_outlined: WpSymbol.plug,
    Icons.add: WpSymbol.plus,
    Icons.add_rounded: WpSymbol.plus,
    Icons.extension_outlined: WpSymbol.puzzle,
    Icons.refresh: WpSymbol.refreshCw,
    Icons.sync: WpSymbol.refreshCw,
    Icons.replay: WpSymbol.rotateCcw,
    Icons.replay_rounded: WpSymbol.rotateCcw,
    Icons.undo: WpSymbol.rotateCcw,
    Icons.refresh_rounded: WpSymbol.rotateCw,
    Icons.redo: WpSymbol.rotateCw,
    Icons.undo_rounded: WpSymbol.undo,
    Icons.redo_rounded: WpSymbol.redo,
    Icons.document_scanner_outlined: WpSymbol.scanText,
    Icons.search: WpSymbol.search,
    Icons.dns_outlined: WpSymbol.server,
    Icons.settings_outlined: WpSymbol.settings,
    Icons.ios_share: WpSymbol.share,
    Icons.share_outlined: WpSymbol.share,
    Icons.shield_outlined: WpSymbol.shieldCheck,
    Icons.verified_user_outlined: WpSymbol.shieldCheck,
    Icons.skip_next_outlined: WpSymbol.nextSentence,
    Icons.skip_previous_outlined: WpSymbol.previousSentence,
    Icons.smartphone: WpSymbol.smartphone,
    Icons.phone_iphone: WpSymbol.smartphone,
    Icons.auto_awesome: WpSymbol.sparkles,
    Icons.auto_awesome_outlined: WpSymbol.sparkles,
    Icons.star: WpSymbol.star,
    Icons.star_border: WpSymbol.star,
    Icons.star_border_rounded: WpSymbol.star,
    Icons.star_outline: WpSymbol.star,
    Icons.star_rounded: WpSymbol.star,
    Icons.stop: WpSymbol.square,
    Icons.stop_outlined: WpSymbol.square,
    Icons.stop_rounded: WpSymbol.square,
    Icons.format_quote: WpSymbol.textQuote,
    Icons.delete_outline: WpSymbol.trash2,
    Icons.tv: WpSymbol.tv,
    Icons.text_fields: WpSymbol.textSize,
    Icons.title: WpSymbol.type,
    Icons.person: WpSymbol.user,
    Icons.person_outline: WpSymbol.userRound,
    Icons.people_outline: WpSymbol.users,
    Icons.groups_outlined: WpSymbol.users,
    Icons.volume_up_outlined: WpSymbol.volume2,
    Icons.center_focus_strong_outlined: WpSymbol.wholeWord,
    Icons.wifi_off: WpSymbol.wifiOff,
    Icons.close: WpSymbol.x,
    Icons.close_rounded: WpSymbol.x,
    Icons.short_text: WpSymbol.menu,
    Icons.short_text_rounded: WpSymbol.menu,
    Icons.tune: WpSymbol.adjust,
    Icons.open_in_full: WpSymbol.expand,
    Icons.keyboard_outlined: WpSymbol.keyboard,
    Icons.folder_outlined: WpSymbol.folder,
    Icons.note_add_outlined: WpSymbol.writeChat,
    Icons.music_note_outlined: WpSymbol.musicNote,
    Icons.view_sidebar_outlined: WpSymbol.sidebarGlyph,
    Icons.play_arrow: WpSymbol.solidPlay,
    Icons.play_arrow_rounded: WpSymbol.solidPlay,
  };
}

class _GlyphPainter extends CustomPainter {
  const _GlyphPainter(this.symbol, this.color, this.mirror);
  final WpSymbol symbol;
  final Color color;
  final bool mirror;

  @override
  void paint(Canvas canvas, Size size) {
    if (mirror) {
      canvas.save();
      canvas.translate(size.width, 0);
      canvas.scale(-1, 1);
    }
    symbol.paint(canvas, size, color);
    if (mirror) canvas.restore();
  }

  @override
  bool shouldRepaint(_GlyphPainter old) =>
      old.symbol != symbol || old.color != color || old.mirror != mirror;
}
