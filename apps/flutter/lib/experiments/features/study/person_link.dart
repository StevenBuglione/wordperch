import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../catalog/samples.dart';
import '../../ui/person_badge.dart';

extension ExplorerLayout on Display {
  double get space => couch
      ? 30
      : split
      ? 24
      : 16;
  double get caption => couch
      ? 26
      : split
      ? 17
      : 15;
  double get copy => couch
      ? 30
      : split
      ? 18
      : 17;
  double get headline => couch
      ? 68
      : split
      ? 41
      : short
      ? 29
      : 33;
  double get margin => couch
      ? 54
      : wide
      ? (w < 1200 ? 38 : 64)
      : split
      ? 44
      : short
      ? 8
      : 20;
  double get contentWidth => couch
      ? 1520
      : wide
      ? 1170
      : 710;
}

class PersonLink extends StatelessWidget {
  const PersonLink(this.d, this.i, {super.key});
  final Display d;
  final int i;
  @override
  Widget build(BuildContext context) => Press(
    people[i].name,
    () => context.read<AppNavigation>().go(Destination.sceneBio, id: i),
    Padding(
      padding: EdgeInsets.symmetric(vertical: d.space * .52),
      child: Row(
        children: [
          PersonBadge(StoryMark.from(people[i].mark), d.couch ? 114 : 70),
          gap(d.space),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(people[i].name, d.copy * 1.32, book: true),
                text(people[i].role, d.caption, color: muted),
              ],
            ),
          ),
          WpGlyph(Icons.chevron_right, size: d.caption, color: muted),
        ],
      ),
    ),
    first: d.couch && i == 0,
    grow: false,
    radius: 20,
  );
}
