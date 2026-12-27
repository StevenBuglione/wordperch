import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/music_shelf.dart';
import '../../domain/music.dart';
import '../../kit.dart';
import '../../ui/leave_page.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/route.dart';
import 'cover.dart';
import 'desk.dart';
import 'rows.dart';

class AlbumPage extends StatefulWidget {
  const AlbumPage(
    this.desk,
    this.source,
    this.item, {
    required this.purpose,
    required this.choose,
    this.chosen = false,
    super.key,
  });
  final MusicDesk desk;
  final MusicSource source;
  final MusicItem item;
  final Worded purpose;
  final Future<void> Function() choose;
  final bool chosen;

  @override
  State<AlbumPage> createState() => _AlbumPageState();
}

class _AlbumPageState extends State<AlbumPage> {
  static const _most = 500;
  late final MusicPreview preview = widget.desk.preview;
  late List<MusicItem> tracks = [
    if (widget.item.kind == MusicItemKind.track) widget.item,
  ];
  bool whole = false, saving = false;
  Object? failure;
  Color? color;

  @override
  void initState() {
    super.initState();
    preview.addListener(heard);
    if (tracks.isEmpty) {
      unawaited(load());
    } else {
      whole = true;
    }
  }

  @override
  void dispose() {
    preview.removeListener(heard);
    scheduleMicrotask(preview.stop);
    super.dispose();
  }

  void heard() {
    if (!mounted) return;
    setState(() {});
    if (preview.trouble != null) {
      toast(context, context.words.musicCannotPlay);
    }
  }

  Future<void> load() async {
    setState(() => failure = null);
    try {
      String? cursor;
      final found = <MusicItem>[];
      do {
        final page = await widget.desk.shelf.inside(
          widget.source.id,
          widget.item.id,
          cursor: cursor,
        );
        if (!mounted) return;
        found.addAll(page.items);
        cursor = page.next;
        setState(() => tracks = [...found]);
      } while (cursor != null && found.length < _most);
      setState(() => whole = cursor == null);
    } on ApiFailure catch (e) {
      if (mounted) setState(() => failure = e);
    }
  }

  Future<void> use() async {
    if (saving) return;
    if (widget.chosen) {
      Navigator.pop(context);
      return;
    }
    setState(() => saving = true);
    try {
      preview.stop();
      await holdPage(context, widget.choose);
      if (mounted) leavePage(context, true);
    } on ApiFailure catch (e) {
      if (!mounted) return;
      setState(() => saving = false);
      toast(context, musicError(context, e));
    }
  }

  void hear(int at) => preview.on && preview.track == tracks[at].id
      ? preview.stop()
      : preview.hear(widget.source, widget.item, start: at);

  @override
  Widget build(BuildContext context) {
    final w = context.words, item = widget.item;
    final base = preferenceBackground(context, sheet: true);
    final streams = widget.source.can.streams;
    final minutes = item.details?.seconds ?? 0;
    final facts = [
      if (item.kind == MusicItemKind.track)
        ?item.details?.album
      else ...[
        ?item.details?.year,
        if (whole) w.musicTrackCount(tracks.length, tracks.length),
      ],
      if (minutes > 0) w.musicMinutes((minutes / 60).round().clamp(1, 1 << 20)),
    ].join(' · ');
    return Scaffold(
      backgroundColor: base,
      body: AnimatedContainer(
        duration: motion(context, 280),
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              Color.lerp(
                base,
                color ?? base,
                Tones.of(context) == Tones.paper ? .3 : .38,
              )!,
              base,
            ],
            stops: const [0, .62],
          ),
        ),
        child: UnderHeading(
          const SettingsHeading(''),
          CustomScrollView(
            physics: const BouncingScrollPhysics(
              parent: AlwaysScrollableScrollPhysics(),
            ),
            slivers: [
              const SliverToBoxAdapter(child: HeadingRoom()),
              SliverPadding(
                padding: const EdgeInsets.symmetric(horizontal: 20),
                sliver: SliverToBoxAdapter(
                  child: Column(
                    children: [
                      MusicCover(
                        widget.desk,
                        widget.source.id,
                        item.id,
                        item.title,
                        displayOf(context).short ? 132 : 216,
                        lifted: true,
                        colored: (value) => setState(() => color = value),
                      ),
                      gap(20),
                      Semantics(
                        header: true,
                        child: text(
                          item.title,
                          25,
                          weight: FontWeight.w700,
                          tracking: -.6,
                          align: TextAlign.center,
                          phone: PhoneText.heading,
                        ),
                      ),
                      if (item.details?.artist case final artist?) ...[
                        gap(2),
                        text(
                          artist,
                          18,
                          tracking: -.3,
                          align: TextAlign.center,
                          phone: PhoneText.body,
                        ),
                      ],
                      if (facts.isNotEmpty) ...[
                        gap(5),
                        text(
                          facts,
                          14,
                          color: muted,
                          align: TextAlign.center,
                          phone: PhoneText.second,
                        ),
                      ],
                      gap(18),
                      Row(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: [
                          Flexible(
                            child: action(
                              widget.chosen ? w.musicInBook : widget.purpose(w),
                              widget.chosen ? Icons.check : null,
                              use,
                              primary: true,
                              prominent: true,
                              size: 50,
                            ),
                          ),
                          if (streams) ...[
                            gap(12),
                            circle(
                              preview.on ? w.musicStop : w.musicHear,
                              preview.on
                                  ? Icons.pause_rounded
                                  : Icons.play_arrow_rounded,
                              () => preview.on
                                  ? preview.stop()
                                  : preview.hear(widget.source, item),
                              size: 50,
                            ),
                          ],
                        ],
                      ),
                      gap(20),
                    ],
                  ),
                ),
              ),
              if (failure case final problem?)
                SliverToBoxAdapter(
                  child: Notice(musicError(context, problem), retry: load),
                )
              else
                SliverPadding(
                  padding: EdgeInsets.fromLTRB(
                    20,
                    0,
                    20,
                    28 + MediaQuery.paddingOf(context).bottom,
                  ),
                  sliver: SliverList.builder(
                    itemCount: tracks.length,
                    itemBuilder: (_, n) => _Track(
                      n + 1,
                      tracks[n],
                      streams ? () => hear(n) : null,
                      hearing: preview.on && preview.track == tracks[n].id,
                      last: n == tracks.length - 1,
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Track extends StatelessWidget {
  const _Track(
    this.number,
    this.track,
    this.tap, {
    required this.hearing,
    required this.last,
  });
  final int number;
  final MusicItem track;
  final VoidCallback? tap;
  final bool hearing, last;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final seconds = track.details?.seconds ?? 0;
    final row = Container(
      constraints: const BoxConstraints(minHeight: 50),
      padding: const EdgeInsets.symmetric(vertical: 10),
      decoration: BoxDecoration(
        border: last
            ? null
            : Border(
                bottom: BorderSide(
                  width: .5,
                  color: tones.ink.withValues(alpha: .14),
                ),
              ),
      ),
      child: Row(
        children: [
          SizedBox(
            width: 34,
            child: hearing
                ? Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: WpGlyph(
                      Icons.volume_up_outlined,
                      size: 18,
                      color: tones.accent,
                    ),
                  )
                : text(
                    '$number',
                    16,
                    color: muted,
                    lines: 1,
                    phone: PhoneText.second,
                  ),
          ),
          Expanded(
            child: text(
              track.title,
              17,
              lines: stacksRows(context) ? null : 2,
              tracking: -.2,
              weight: hearing ? FontWeight.w600 : FontWeight.w400,
            ),
          ),
          if (seconds > 0) ...[
            gap(10),
            text(clock(seconds), 14, color: muted, phone: PhoneText.second),
          ],
        ],
      ),
    );
    final tap = this.tap;
    if (tap == null) return row;
    return Semantics(
      selected: hearing,
      child: Press(
        context.words.musicHearTrack(track.title),
        tap,
        row,
        grow: false,
        radius: 12,
      ),
    );
  }
}
