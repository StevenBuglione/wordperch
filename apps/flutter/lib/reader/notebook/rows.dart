import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/unbroken.dart';
import '../../ui/wp_glyph.dart';
import '../market/parts.dart' show largeText;

class NotesRow extends StatelessWidget {
  const NotesRow({
    required this.name,
    required this.icon,
    required this.run,
    this.detail,
    this.trailing,
    this.tint,
    this.italic = false,
    super.key,
  });
  final String name;
  final String? detail, trailing;
  final IconData icon;
  final Color? tint;
  final bool italic;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final large = largeText(context);
    final lines = large ? null : 2;
    final more = detail?.replaceAll(RegExp(r'\s+'), ' ').trim() ?? '';
    return Press(
      [name, if (more.isNotEmpty) more, ?trailing].join('. '),
      run,
      DecoratedBox(
        decoration: BoxDecoration(
          border: Border(
            top: BorderSide(color: tone.ink.withValues(alpha: .13)),
          ),
        ),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 66),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 13),
            child: Row(
              children: [
                SizedBox(
                  width: 36,
                  child: Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: WpGlyph(icon, size: 22, color: tint ?? tone.accent),
                  ),
                ),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 2,
                    children: [
                      Unbroken.of(
                        context,
                        Text(
                          name,
                          maxLines: lines,
                          overflow: large ? null : TextOverflow.ellipsis,
                          style: italic
                              ? type(
                                  17,
                                  book: true,
                                  color: tone.ink,
                                ).copyWith(fontStyle: FontStyle.italic)
                              : type(
                                  17,
                                  weight: FontWeight.w600,
                                  tracking: -.2,
                                  height: 1.25,
                                  color: tone.ink,
                                ),
                        ),
                      ),
                      if (more.isNotEmpty)
                        text(
                          more,
                          15,
                          color: tone.coverCaption,
                          lines: lines,
                          height: 1.32,
                        ),
                      if (trailing case final said? when large)
                        text(said, 15, color: tone.coverCaption),
                    ],
                  ),
                ),
                if (trailing case final said? when !large)
                  Padding(
                    padding: const EdgeInsetsDirectional.only(start: 12),
                    child: text(said, 15, color: tone.coverCaption),
                  ),
              ],
            ),
          ),
        ),
      ),
      grow: false,
      radius: 0,
    );
  }
}

class NotesPill extends StatelessWidget {
  const NotesPill(this.label, this.run, {this.first = false, super.key});
  final String label;
  final VoidCallback run;
  final bool first;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final words = Center(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
        child: Text(
          label,
          maxLines: 2,
          textAlign: TextAlign.center,
          overflow: TextOverflow.ellipsis,
          style: type(
            17,
            weight: FontWeight.w600,
            tracking: -.2,
            height: 1.15,
            color: first ? tone.navigationCanvas : tone.ink,
          ),
        ),
      ),
    );
    final box = ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 52),
      child: words,
    );
    return Press(
      label,
      run,
      first
          ? DecoratedBox(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(UiCorner.menu),
                color: tone.ink,
              ),
              child: box,
            )
          : GlassSurface(radius: UiCorner.menu, child: box),
      radius: UiCorner.menu,
      grow: false,
    );
  }
}

class NotesPills extends StatelessWidget {
  const NotesPills({
    required this.write,
    required this.writeLabel,
    this.talk,
    this.talkLabel = '',
    super.key,
  });
  final VoidCallback write;
  final VoidCallback? talk;
  final String writeLabel, talkLabel;

  @override
  Widget build(BuildContext context) {
    final pills = [
      if (talk case final talk?) NotesPill(talkLabel, talk, first: true),
      NotesPill(writeLabel, write, first: talk == null),
    ];
    if (MediaQuery.textScalerOf(context).scale(16) > 23) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 10,
        children: pills,
      );
    }
    return IntrinsicHeight(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 10,
        children: [for (final pill in pills) Expanded(child: pill)],
      ),
    );
  }
}
