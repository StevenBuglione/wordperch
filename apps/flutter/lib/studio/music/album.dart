import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/settings/heading.dart';
import '../../reader/settings/route.dart';
import '../../ui/wp_glyph.dart';
import 'art.dart';
import 'sample.dart';

class AlbumPage extends StatefulWidget {
  const AlbumPage(
    this.state,
    this.music, {
    required this.purpose,
    required this.choose,
    super.key,
  });
  final MusicState state;
  final Music music;
  final String purpose;
  final ValueChanged<Music> choose;

  @override
  State<AlbumPage> createState() => _AlbumPageState();
}

class _AlbumPageState extends State<AlbumPage> {
  int? hearing;

  @override
  Widget build(BuildContext context) {
    final music = widget.music;
    final base = preferenceBackground(context, sheet: true);
    final chosen = widget.state.music == music;
    return Scaffold(
      backgroundColor: base,
      body: DecoratedBox(
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              if (music.art case final art?)
                Color.lerp(
                  base,
                  art.light,
                  Tones.of(context) == Tones.paper ? .3 : .55,
                )!
              else
                base,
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
                padding: EdgeInsets.fromLTRB(
                  20,
                  0,
                  20,
                  28 + MediaQuery.paddingOf(context).bottom,
                ),
                sliver: SliverToBoxAdapter(
                  child: Column(
                    children: [
                      MusicCover(music, 216, lifted: true),
                      gap(20),
                      Semantics(
                        header: true,
                        child: text(
                          music.title,
                          25,
                          weight: FontWeight.w700,
                          tracking: -.6,
                          align: TextAlign.center,
                        ),
                      ),
                      if (music.artist case final artist?) ...[
                        gap(2),
                        text(artist, 18, tracking: -.3),
                      ],
                      gap(5),
                      text(
                        [
                          ?music.year,
                          music.tracks.length == 1
                              ? '1 track'
                              : '${music.tracks.length} tracks',
                          '${music.minutes} min',
                        ].join(' · '),
                        14,
                        color: muted,
                      ),
                      gap(18),
                      Row(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: [
                          Flexible(
                            child: action(
                              chosen ? 'In this book' : widget.purpose,
                              chosen ? Icons.check : null,
                              () {
                                widget.choose(music);
                                Navigator.pop(context);
                              },
                              primary: true,
                              prominent: true,
                              size: 50,
                            ),
                          ),
                          gap(12),
                          circle(
                            hearing == null ? 'Hear it' : 'Stop',
                            hearing == null
                                ? Icons.play_arrow_rounded
                                : Icons.pause_rounded,
                            () => setState(
                              () => hearing = hearing == null ? 0 : null,
                            ),
                            size: 50,
                          ),
                        ],
                      ),
                      gap(20),
                      for (final (n, track) in music.tracks.indexed)
                        _Track(
                          n + 1,
                          track,
                          hearing: hearing == n,
                          last: n == music.tracks.length - 1,
                          () =>
                              setState(() => hearing = hearing == n ? null : n),
                        ),
                    ],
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
  final Track track;
  final VoidCallback tap;
  final bool hearing, last;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Press(
      'Hear ${track.title}',
      tap,
      Container(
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
                  : text('$number', 16, color: muted),
            ),
            Expanded(
              child: text(
                track.title,
                17,
                lines: 2,
                tracking: -.2,
                weight: hearing ? FontWeight.w600 : FontWeight.w400,
              ),
            ),
            if (track.seconds > 0) ...[
              gap(10),
              text(clock(track.seconds), 14, color: muted),
            ],
          ],
        ),
      ),
      grow: false,
      radius: 12,
    );
  }
}
