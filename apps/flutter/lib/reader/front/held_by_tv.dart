import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../data/remote.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../remote/desk.dart';
import '../remote_screen.dart';
import '../tv_link.dart' show wayNamed;
import 'parts.dart';
import 'reading_button.dart';

class OnTheTv extends StatelessWidget {
  const OnTheTv(this.tv, {this.centered = true, super.key});
  final RemoteNow tv;
  final bool centered;

  @override
  Widget build(BuildContext context) {
    final words = context.words, ink = Tones.of(context).coverCaption;
    final rests = tv.mode != 'pages' && !tv.playing;
    return Padding(
      padding: EdgeInsets.symmetric(horizontal: centered ? 32 : 0),
      child: Row(
        mainAxisAlignment: centered
            ? MainAxisAlignment.center
            : MainAxisAlignment.start,
        spacing: 8,
        children: [
          WpGlyph(Icons.tv, size: 19, color: ink),
          Flexible(
            child: Semantics(
              liveRegion: true,
              child: text(
                switch (tv.mode) {
                  _ when rests => words.homePausedOn(tv.name),
                  'listen' => words.homeListeningOn(tv.name),
                  _ => words.homeReadingOn(tv.name),
                },
                PhoneText.body.size,
                tracking: -.35,
                color: ink,
                align: centered ? TextAlign.center : TextAlign.start,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class TakeOver extends StatefulWidget {
  const TakeOver(this.session, this.tv, {super.key});
  final LibrarySession session;
  final RemoteNow tv;

  @override
  State<TakeOver> createState() => _TakeOverState();
}

class _TakeOverState extends State<TakeOver> {
  bool _taking = false;

  Future<void> _take([ReadingWay? way]) async {
    if (_taking) return;
    _taking = true;
    Haptics.open();
    final desk = RemoteDesk(widget.session, widget.tv.id, page: false);
    try {
      final open = await desk.bringHere(way: way);
      if (mounted) open?.call();
    } finally {
      desk.dispose();
      _taking = false;
    }
  }

  Future<void> _choose(ReadingWay now) async {
    final way = await chooseReadingWay(context, now);
    if (way != null && mounted) await _take(way);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words, tv = widget.tv;
    final way = wayNamed(tv.mode) ?? ReadingWay.page;
    final alone = giantText(context);
    final here = Semantics(
      hint: words.libraryChooseWay,
      child: FrontButton(
        words.homeContinueHere,
        () => unawaited(_take()),
        icon: readingMarks[way],
        width: double.infinity,
        room: pageRoom(context, alone ? 0 : 60),
        hold: () => unawaited(_choose(way)),
      ),
    );
    final ink = Tones.of(context).ink;
    final remote = Press(
      words.withTvRemoteOf(tv.name),
      () => showRemote(context, widget.session, tv.id, tv.name),
      Container(
        width: 50,
        height: 50,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: ink.withValues(alpha: .16),
        ),
        child: WpGlyph(Icons.settings_remote, color: ink),
      ),
      radius: 25,
      grow: false,
      feel: true,
    );
    return alone
        ? Column(spacing: 12, children: [here, remote])
        : Row(
            spacing: 10,
            children: [
              Expanded(child: here),
              remote,
            ],
          );
  }
}
