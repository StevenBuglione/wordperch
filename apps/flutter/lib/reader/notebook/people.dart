import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/note_page.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/cover_tint.dart';
import '../i18n/language.dart';
import 'titles.dart';

class PeopleStrip extends StatelessWidget {
  const PeopleStrip(this.people, this.tint, this.open, {super.key});
  final List<PageCard> people;
  final CoverTint tint;
  final ValueChanged<PageCard> open;

  @override
  Widget build(BuildContext context) => Semantics(
    label: context.words.pagesPeople,
    container: true,
    explicitChildNodes: true,
    child: SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      clipBehavior: Clip.none,
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 30),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 16,
        children: [
          for (final (i, person) in people.indexed)
            _Person(person, tint, i, () => open(person)),
        ],
      ),
    ),
  );
}

class _Person extends StatelessWidget {
  const _Person(this.person, this.tint, this.at, this.open);
  final PageCard person;
  final CoverTint tint;
  final int at;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final flat = tone == Tones.contrast;
    final name = pageTitle(context.words, person);
    final mix = (at % 3) / 2;
    final a = Color.lerp(tint.start, tint.end, mix)!;
    final b = Color.lerp(tint.end, tint.start, mix)!;
    return Press(
      name,
      open,
      SizedBox(
        width: MediaQuery.textScalerOf(context).scale(68).clamp(68, 148),
        child: Column(
          spacing: 8,
          children: [
            Container(
              width: 62,
              height: 62,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: flat ? tone.raised : null,
                gradient: flat
                    ? null
                    : LinearGradient(
                        begin: Alignment.topLeft,
                        end: Alignment.bottomRight,
                        colors: [
                          a.withValues(alpha: .62),
                          b.withValues(alpha: .26),
                        ],
                      ),
                border: Border.all(color: tone.ink.withValues(alpha: .16)),
              ),
              child: ExcludeSemantics(
                child: MediaQuery.withNoTextScaling(
                  child: Text(
                    name.characters.first.toUpperCase(),
                    style: type(
                      28,
                      book: !displayOf(context).mobile,
                      weight: displayOf(context).mobile
                          ? FontWeight.w700
                          : null,
                      height: 1,
                      color: tone.ink,
                      optical: true,
                    ),
                  ),
                ),
              ),
            ),
            text(
              name,
              13,
              lines: 2,
              height: 1.2,
              align: TextAlign.center,
              weight: FontWeight.w500,
            ),
          ],
        ),
      ),
      grow: false,
      radius: UiCorner.cell,
    );
  }
}
