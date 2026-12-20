import 'package:flutter/material.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/reader_segments.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';

Widget studyPage(
  BuildContext context,
  LibrarySession session,
  CatalogBook book,
  String title,
  Widget child, {
  bool quiet = false,
}) {
  final d = displayOf(context);
  final tv = d.couch;
  if (!d.readerChrome && !tv) return Subpage(title, child);
  final backSize = tv ? 68.0 : 44.0;
  return Scaffold(
    backgroundColor: Tones.of(context).canvas,
    body: BookLight(
      session,
      book,
      dim: tv
          ? (quiet ? .69 : .52)
          : quiet
          ? .53
          : .16,
      immersive: tv,
      SafeArea(
        child: Column(
          children: [
            Padding(
              padding: tv
                  ? const EdgeInsets.fromLTRB(32, 18, 32, 0)
                  : const EdgeInsets.fromLTRB(16, 5, 16, 6),
              child: Row(
                children: [
                  if (Navigator.canPop(context))
                    GlassSurface(
                      child: circle(
                        context.words.commonBack,
                        Icons.arrow_back_ios_new,
                        () => Navigator.maybePop(context),
                        flat: true,
                        size: backSize,
                      ),
                    )
                  else
                    SizedBox(width: backSize),
                  Expanded(
                    child: Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 10),
                      child: Semantics(
                        header: true,
                        child: text(
                          title,
                          tv ? 29 : 17,
                          weight: FontWeight.w600,
                          lines: 2,
                          align: TextAlign.center,
                        ),
                      ),
                    ),
                  ),
                  SizedBox(width: backSize),
                ],
              ),
            ),
            Expanded(child: child),
          ],
        ),
      ),
    ),
  );
}

class StudyChoice extends StatelessWidget {
  const StudyChoice(this.values, this.current, this.pick, {super.key});
  final Map<String, String> values;
  final String current;
  final ValueChanged<String> pick;
  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return LayoutBuilder(
      builder: (c, b) {
        final width = (b.maxWidth - 6) / values.length - 12;
        final fits =
            values.length <= 3 &&
            values.values.every((s) {
              final painter = TextPainter(
                text: TextSpan(
                  text: s,
                  style: type(15, weight: FontWeight.w600),
                ),
                textDirection: Directionality.of(c),
                textScaler: MediaQuery.textScalerOf(c),
              )..layout();
              final fits = painter.width <= width;
              painter.dispose();
              return fits;
            });
        if (fits) {
          return DecoratedBox(
            decoration: pane(fill: tone.surface(c), radius: 60),
            child: ReaderSegments(
              values: values,
              selected: current,
              choose: pick,
            ),
          );
        }
        return DecoratedBox(
          decoration: pane(fill: tone.surface(c), radius: 19),
          child: Column(
            children: [
              for (final (i, e) in values.entries.indexed) ...[
                if (i > 0) Divider(height: 1, indent: 16, color: tone.control),
                Semantics(
                  selected: e.key == current,
                  inMutuallyExclusiveGroup: true,
                  child: Press(
                    e.value,
                    () {
                      if (e.key != current) pick(e.key);
                    },
                    Container(
                      constraints: const BoxConstraints(minHeight: 47),
                      padding: const EdgeInsets.symmetric(
                        horizontal: 16,
                        vertical: 8,
                      ),
                      child: Row(
                        children: [
                          Expanded(child: text(e.value, 17)),
                          if (e.key == current)
                            WpGlyph(
                              Icons.check,
                              size: 20,
                              color: GlassSurface.selection(c),
                            ),
                        ],
                      ),
                    ),
                    grow: false,
                  ),
                ),
              ],
            ],
          ),
        );
      },
    );
  }
}
