import 'package:material_ui/material_ui.dart';

import '../press.dart';
import '../tones.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'glass.dart';
import 'menu.dart';
import 'standing.dart';

typedef CouchPerson = ({
  String name,
  String said,
  Widget face,
  IconData? mark,
  bool here,
  VoidCallback run,
});

class CouchPeople extends StatelessWidget {
  const CouchPeople(this.title, this.people, {required this.first, super.key});
  final String title;
  final List<CouchPerson> people;
  final FocusNode first;

  int get _lit {
    final other = people.indexWhere((one) => !one.here);
    return other < 0 || other == people.length - 1 ? 0 : other;
  }

  @override
  Widget build(BuildContext context) => CouchGlass(
    radius: 44,
    child: SizedBox(
      width:
          (CouchMenu.width + 84) *
          (MediaQuery.textScalerOf(context).scale(27) / 27).clamp(1, 1.8),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(20, 26, 20, 22),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
              child: Semantics(
                header: true,
                child: text(
                  title,
                  24,
                  weight: FontWeight.w500,
                  tracking: -.2,
                  color: Tones.of(context).ink.withValues(alpha: .74),
                  lines: 1,
                ),
              ),
            ),
            for (final (i, person) in people.indexed)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: _row(person, i == _lit ? first : null),
              ),
          ],
        ),
      ),
    ),
  );

  Widget _row(CouchPerson person, FocusNode? node) => Semantics(
    selected: person.here,
    child: Press(
      person.said,
      person.run,
      Builder(
        builder: (context) => Container(
          constraints: const BoxConstraints(minHeight: 74),
          padding: const EdgeInsets.symmetric(horizontal: 12),
          child: Row(
            spacing: 16,
            children: [
              person.face,
              Expanded(
                child: text(
                  person.name,
                  28,
                  weight: Standing.of(context)
                      ? FontWeight.w600
                      : FontWeight.w500,
                  tracking: -.3,
                  lines: 1,
                ),
              ),
              if (person.mark case final mark?)
                Padding(
                  padding: const EdgeInsets.only(right: 10),
                  child: WpGlyph(mark, size: 28),
                ),
            ],
          ),
        ),
      ),
      radius: 37,
      grow: false,
      focusNode: node,
    ),
  );
}
