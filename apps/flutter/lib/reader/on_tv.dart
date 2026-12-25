import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/remote.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'remote_screen.dart';

class OnTv extends StatefulWidget {
  const OnTv(this.session, {super.key});
  final LibrarySession session;
  @override
  State<OnTv> createState() => _OnTvState();
}

class _OnTvState extends State<OnTv> {
  bool _active = false;
  List<RemoteNow> _shown = const [];

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final visible =
        TickerMode.valuesOf(context).enabled &&
        ModalRoute.isCurrentOf(context) == true;
    if (visible == _active) return;
    _active = visible;
    if (_active) {
      widget.session.tvs.addListener(_look);
      scheduleMicrotask(_look);
    } else {
      widget.session.tvs.removeListener(_look);
    }
  }

  @override
  void dispose() {
    if (_active) widget.session.tvs.removeListener(_look);
    super.dispose();
  }

  static String _facts(List<RemoteNow> tvs) => [
    for (final tv in tvs)
      [
        tv.id,
        tv.name,
        tv.data['bookId'],
        tv.book.title,
        tv.chapter,
        tv.field?.id,
      ].join('|'),
  ].join('\n');

  void _look() {
    if (!mounted || !_active) return;
    final next = [
      for (final tv in widget.session.tvs.on)
        if (tv.reading || tv.field != null) tv,
    ];
    if (_facts(next) != _facts(_shown)) setState(() => _shown = next);
  }

  @override
  Widget build(BuildContext context) => AnimatedSize(
    duration: motion(context, 240),
    curve: Curves.easeOutCubic,
    alignment: Alignment.topCenter,
    child: Column(
      children: [
        for (final tv in _shown)
          _TvRow(widget.session, tv, key: ValueKey(tv.id)),
      ],
    ),
  );
}

class _TvRow extends StatelessWidget {
  const _TvRow(this.session, this.tv, {super.key});
  final LibrarySession session;
  final RemoteNow tv;

  static const _cover = 52.0;

  @override
  Widget build(BuildContext context) {
    final w = context.words, tones = Tones.of(context);
    final on = w.remoteOnNamed(tv.name);
    final chapter = tv.chapter?.trim() ?? '';
    final line = tv.field != null
        ? w.remoteTypeOnTv
        : [tv.book.title, if (chapter.isNotEmpty) chapter].join(' · ');
    final d = displayOf(context);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        d.mobile ? UiEdge.page : d.inset,
        14,
        d.mobile ? UiEdge.page : d.inset,
        0,
      ),
      child: Press(
        '$on. $line. ${w.remoteOpen}',
        () => showRemote(context, session, tv.id, tv.name),
        DecoratedBox(
          decoration: pane(fill: tones.surface(context), radius: UiCorner.card),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(12, 10, 14, 10),
            child: Row(
              children: [
                if (tv.reading) ...[
                  BookCover(session, tv.book, _cover, cut: CoverCut.seated),
                  const SizedBox(width: 13),
                ] else
                  const SizedBox(width: 4, height: _cover),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        children: [
                          WpGlyph(Icons.tv, size: 15, color: tones.secondary),
                          const SizedBox(width: 6),
                          Flexible(
                            child: Text(
                              on,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: type(14, color: tones.secondary),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 2),
                      Text(
                        line,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: type(
                          17,
                          weight: FontWeight.w600,
                          color: tones.ink,
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(width: 8),
                WpGlyph(Icons.chevron_right, size: 20, color: tones.secondary),
              ],
            ),
          ),
        ),
        radius: UiCorner.card,
        grow: false,
        feel: true,
      ),
    );
  }
}
