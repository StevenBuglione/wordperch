import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../accounts/profile.dart';
import '../library/covers.dart';
import 'reading_controller.dart';

class PageText extends StatelessWidget {
  const PageText(this.d, this.follow, {super.key});
  final Display d;
  final bool follow;
  @override
  Widget build(BuildContext context) {
    final r = context.read<ReadingController>();
    final prefs = context.watch<ReaderPreferences>();
    final size =
        (d.couch
            ? 39.0
            : d.split
            ? 25.0
            : 21.0) +
        prefs.font * 3 +
        (context.select<Profile, bool>((p) => p.on('Larger type')) ? 4 : 0);
    final style = type(
      size,
      book: prefs.face == 0,
      height: prefs.space ? 1.84 : 1.52,
    );
    return SingleChildScrollView(
      padding: EdgeInsets.symmetric(vertical: d.couch ? 28 : 16),
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: d.couch ? 1180 : 650),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text('Chapter ${r.chapter + 1}', d.meta, color: gold),
            gap(d.couch ? 28 : 16),
            text(r.heading, d.titleSize, book: true),
            gap(16),
            if (r.id == 0 && r.chapter == 6)
              Text('Jory held the key up to the light.', style: style),
            gap(16),
            _Passage(style, follow),
          ],
        ),
      ),
    );
  }
}

class _Passage extends StatelessWidget {
  const _Passage(this.style, this.follow);
  final TextStyle style;
  final bool follow;
  @override
  Widget build(BuildContext context) {
    final r = context.watch<ReadingController>(),
        nav = context.read<AppNavigation>();
    final selected = context.watch<ReaderPreferences>().mark(r.id, r.chapter);
    final spoken = follow || r.word > 0;
    final chunks = [
      if (spoken) r.words.take(r.word).join(' '),
      if (spoken) r.current,
      if (spoken) r.words.skip(r.word + 1).join(' '),
    ];
    void select() => nav.go(Destination.mark);
    final body = selected != null
        ? style.copyWith(backgroundColor: hues[selected].withValues(alpha: .25))
        : style;
    return Semantics(
      label: 'Select passage',
      button: true,
      onTap: select,
      child: InkWell(
        onTap: select,
        onLongPress: select,
        child: !spoken
            ? Text(r.text, style: body)
            : Text.rich(
                TextSpan(
                  style: body,
                  children: [
                    if (chunks[0].isNotEmpty) TextSpan(text: '${chunks[0]} '),
                    TextSpan(
                      text: chunks[1],
                      style: TextStyle(
                        backgroundColor: gold.withValues(alpha: .3),
                      ),
                    ),
                    if (chunks[2].isNotEmpty) TextSpan(text: ' ${chunks[2]}'),
                  ],
                ),
              ),
      ),
    );
  }
}
