import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/settings/route.dart';
import '../../ui/wp_glyph.dart';
import 'art.dart';
import 'mark.dart';
import 'sample.dart';

class MusicLine extends StatelessWidget {
  const MusicLine(
    this.title, {
    required this.leading,
    required this.onTap,
    this.detail,
    this.trailing,
    this.divider = true,
    this.strong = false,
    this.indent = 68,
    super.key,
  });
  final String title;
  final String? detail;
  final Widget leading;
  final Widget? trailing;
  final VoidCallback onTap;
  final bool divider, strong;
  final double indent;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Press(
      [title, ?detail].join(', '),
      onTap,
      Stack(
        children: [
          Container(
            constraints: const BoxConstraints(minHeight: 68),
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: Row(
              children: [
                leading,
                gap(14),
                Expanded(
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(
                        title,
                        17,
                        lines: 2,
                        tracking: -.2,
                        weight: strong ? FontWeight.w600 : FontWeight.w400,
                      ),
                      if (detail case final line?) ...[
                        gap(2),
                        text(line, 14, lines: 2, color: muted, tracking: -.1),
                      ],
                    ],
                  ),
                ),
                if (trailing case final end?) ...[gap(10), end],
              ],
            ),
          ),
          if (divider)
            PositionedDirectional(
              start: indent,
              end: 0,
              bottom: 0,
              height: .6,
              child: ColoredBox(color: ink.withValues(alpha: .14)),
            ),
        ],
      ),
      grow: false,
      radius: 12,
    );
  }
}

class Forward extends StatelessWidget {
  const Forward({super.key});
  @override
  Widget build(BuildContext context) => WpGlyph(
    Icons.chevron_right,
    size: 18,
    color: Tones.of(context).ink.withValues(alpha: .4),
  );
}

class MusicGlyph extends StatelessWidget {
  const MusicGlyph(this.mark, this.side, {super.key});
  final Mark mark;
  final double side;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Container(
      width: side,
      height: side,
      alignment: Alignment.center,
      decoration: pane(
        radius: (side * .09).clamp(6.0, 14.0),
        fill: tones.ink.withValues(alpha: .08),
      ),
      child: MarkGlyph(mark, size: side * .44, color: tones.secondary),
    );
  }
}

class PlaylistCover extends StatelessWidget {
  const PlaylistCover(this.of, this.side, {super.key});
  final List<Music> of;
  final double side;
  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: side,
    child: Stack(
      children: [
        PositionedDirectional(
          end: 0,
          top: 0,
          child: Opacity(opacity: .6, child: MusicCover(of.last, side * .74)),
        ),
        PositionedDirectional(
          start: 0,
          bottom: 0,
          child: MusicCover(of.first, side * .82),
        ),
      ],
    ),
  );
}

class BookMusicRow extends StatelessWidget {
  const BookMusicRow(this.state, this.open, {super.key});
  final MusicState state;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: state,
    builder: (context, _) {
      final music = state.music;
      return MusicLine(
        'Music while you read',
        detail: music == null
            ? 'Choose something to play quietly'
            : [music.title, if (state.on) ?music.artist else 'Off'].join(' · '),
        leading: music == null
            ? const MusicGlyph(Mark.note, 52)
            : MusicCover(music, 52),
        trailing: const Forward(),
        onTap: open,
        divider: false,
      );
    },
  );
}

Future<T?> openInside<T>(BuildContext context, Widget page) =>
    Navigator.of(context).push<T>(
      SettingsDetail<T>(
        builder: (_) => page,
        sheet: false,
        reduced: MediaQuery.disableAnimationsOf(context),
      ),
    );
