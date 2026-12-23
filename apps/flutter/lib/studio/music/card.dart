import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/phone_transport.dart';
import '../../ui/reader_slider.dart';
import '../../ui/wp_glyph.dart';
import 'art.dart';
import 'mark.dart';
import 'picker.dart';
import 'sample.dart';

const cardWidth = 354.0;

class MusicCard extends StatefulWidget {
  const MusicCard(this.state, {this.places = false, super.key});
  final MusicState state;
  final bool places;

  @override
  State<MusicCard> createState() => _MusicCardState();
}

class _MusicCardState extends State<MusicCard> {
  late bool choosing = widget.places;
  MusicState get state => widget.state;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: state,
    builder: (context, _) => AnimatedSize(
      duration: motion(context, 240),
      alignment: Alignment.bottomCenter,
      curve: curve,
      child: choosing ? _places(context) : _playing(context),
    ),
  );

  Widget _playing(BuildContext context) {
    final music = state.music!;
    final track = music.tracks[state.sparse ? 0 : 2];
    final large = MediaQuery.textScalerOf(context).scale(1) > 1.4;
    final buttons = [
      if (!state.lost)
        PhoneTransport(
          state.playing ? 'Pause music' : 'Play music',
          state.playing ? TransportMark.pause : TransportMark.play,
          () => state.change(() => state.playing = !state.playing),
          mini: true,
          size: 25,
        ),
      if (!state.sparse && !state.lost)
        PhoneTransport(
          'Next track',
          TransportMark.next,
          () {},
          mini: true,
          size: 25,
        ),
    ];
    final cover = MusicCover(music, 58);
    final names = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        text(
          track.title,
          17,
          lines: 2,
          weight: FontWeight.w600,
          tracking: -.25,
          height: 1.18,
        ),
        if (!state.sparse) ...[
          gap(2),
          text(
            music.artist ?? music.title,
            15,
            lines: 1,
            color: muted,
            tracking: -.1,
          ),
        ],
      ],
    );
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(8, 8, 2, 8),
          child: large
              ? Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(children: [cover, const Spacer(), ...buttons]),
                    gap(10),
                    names,
                  ],
                )
              : Row(
                  children: [
                    cover,
                    gap(12),
                    Expanded(child: names),
                    gap(4),
                    ...buttons,
                  ],
                ),
        ),
        if (state.lost)
          _Lost(state, choose: () => setState(() => choosing = true))
        else if (!state.sparse) ...[
          _Volume(state),
          _CardRow(
            state.place,
            state.place == phonePlace
                ? const WpGlyph(Icons.smartphone, size: 20)
                : MarkGlyph(
                    Mark.speaker,
                    size: 20,
                    color: Tones.of(context).accent,
                  ),
            () => setState(() => choosing = true),
            hint: 'Playing on',
            end: const _Go(),
          ),
        ],
        const _Rule(),
        _CardRow(
          'Choose other music',
          const MarkGlyph(Mark.note, size: 20),
          () {
            final navigator = Navigator.of(context);
            navigator.pop();
            unawaited(openMusic(navigator.context, state));
          },
        ),
        _CardRow('Turn off music', const MarkGlyph(Mark.noNote, size: 20), () {
          state.change(() => state.on = false);
          Navigator.pop(context);
        }),
      ],
    );
  }

  Widget _places(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Row(
        children: [
          circle(
            'Back',
            Icons.arrow_back_ios_new,
            () => setState(() => choosing = false),
            flat: true,
          ),
          gap(2),
          Expanded(
            child: Semantics(
              header: true,
              child: text(
                'Play music on',
                17,
                weight: FontWeight.w600,
                tracking: -.2,
              ),
            ),
          ),
        ],
      ),
      for (final place in places)
        _CardRow(
          place.name,
          place.name == phonePlace
              ? const WpGlyph(Icons.smartphone, size: 20)
              : const MarkGlyph(Mark.speaker, size: 20),
          place.busy
              ? null
              : () => state.change(
                  () => state
                    ..place = place.name
                    ..lost = false,
                ),
          note: state.lost && place.name == state.place
              ? 'Not answering'
              : place.busy
              ? 'In use'
              : null,
          end: !state.lost && place.name == state.place
              ? WpGlyph(Icons.check, size: 20, color: Tones.of(context).accent)
              : null,
        ),
      gap(4),
      if (state.place != phonePlace && !state.lost) ...[
        const _Rule(),
        _Volume(state),
      ],
    ],
  );
}

class _Rule extends StatelessWidget {
  const _Rule();
  @override
  Widget build(BuildContext context) => Divider(
    indent: 8,
    endIndent: 8,
    height: 13,
    color: Tones.of(context).ink.withValues(alpha: .16),
  );
}

class _Go extends StatelessWidget {
  const _Go();
  @override
  Widget build(BuildContext context) => WpGlyph(
    Icons.chevron_right,
    size: 17,
    color: Tones.of(context).secondary,
  );
}

class _Lost extends StatelessWidget {
  const _Lost(this.state, {required this.choose});
  final MusicState state;
  final VoidCallback choose;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(8, 4, 8, 6),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        text(
          'The ${state.place} speaker isn’t answering, so the music has '
          'stopped.',
          15,
          color: muted,
          height: 1.3,
        ),
        gap(12),
        Row(
          spacing: 8,
          children: [
            for (final (label, run) in [
              (
                'Play here',
                () => state.change(
                  () => state
                    ..place = phonePlace
                    ..lost = false
                    ..playing = true,
                ),
              ),
              ('Other speakers', choose),
            ])
              Expanded(
                child: Press(
                  label,
                  run,
                  Container(
                    constraints: const BoxConstraints(minHeight: 44),
                    alignment: Alignment.center,
                    padding: const EdgeInsets.symmetric(
                      horizontal: 8,
                      vertical: 6,
                    ),
                    decoration: pane(fill: Tones.of(context).control),
                    child: text(
                      label,
                      16,
                      weight: FontWeight.w500,
                      align: TextAlign.center,
                    ),
                  ),
                ),
              ),
          ],
        ),
      ],
    ),
  );
}

class _Volume extends StatelessWidget {
  const _Volume(this.state);
  final MusicState state;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12),
      child: SizedBox(
        height: 48,
        child: Row(
          children: [
            MarkGlyph(Mark.soft, size: 18, color: tones.secondary),
            gap(8),
            Expanded(
              child: SliderTheme(
                data: SliderTheme.of(context).copyWith(
                  trackHeight: 5,
                  overlayShape: SliderComponentShape.noOverlay,
                  thumbShape: const RoundSliderThumbShape(
                    enabledThumbRadius: 9,
                    elevation: 2,
                  ),
                ),
                child: ReaderSlider(
                  value: state.volume,
                  activeColor: tones.ink,
                  inactiveColor: tones.ink.withValues(alpha: .18),
                  semanticFormatterCallback: (v) =>
                      'Music volume ${(v * 100).round()}%',
                  onChanged: (v) => state.change(() => state.volume = v),
                ),
              ),
            ),
            gap(8),
            MarkGlyph(Mark.loud, size: 18, color: tones.secondary),
          ],
        ),
      ),
    );
  }
}

class _CardRow extends StatelessWidget {
  const _CardRow(
    this.label,
    this.icon,
    this.run, {
    this.hint,
    this.note,
    this.end,
  });
  final String label;
  final String? hint, note;
  final Widget icon;
  final Widget? end;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) {
    final row = Container(
      constraints: const BoxConstraints(minHeight: 48),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
      child: Row(
        spacing: 12,
        children: [
          icon,
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (hint case final words?) text(words, 13, color: muted),
                text(label, 17, tracking: -.25),
              ],
            ),
          ),
          if (note case final words?) text(words, 15, color: muted),
          ?end,
        ],
      ),
    );
    final name = [?hint, label, ?note].join(', ');
    return run == null
        ? Semantics(
            label: name,
            excludeSemantics: true,
            child: Opacity(opacity: .55, child: row),
          )
        : Press(name, run!, row, radius: 15);
  }
}
