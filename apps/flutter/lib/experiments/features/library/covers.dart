import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/browse_layout.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../catalog/jacket.dart';
import 'catalog_index.dart';

export '../../../ui/browse_layout.dart';

class Album extends StatelessWidget {
  const Album(this.id, this.width, {super.key});
  final int id;
  final double width;
  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: width,
    child: ClipRRect(
      borderRadius: BorderRadius.circular(width * .075),
      child: FractionallySizedBox(
        widthFactor: 3,
        heightFactor: 2,
        alignment: Alignment((id % 3) - 1, (id ~/ 3) * 2 - 1),
        child: Image.asset(
          'assets/audio-review.jpg',
          fit: BoxFit.fill,
          excludeFromSemantics: true,
        ),
      ),
    ),
  );
}

class CoverGrid extends StatelessWidget {
  const CoverGrid(
    this.d,
    this.items, {
    super.key,
    required this.onPick,
    this.controller,
    this.columns,
    this.search = false,
    this.first = true,
  });
  final Display d;
  final List<Hit> items;
  final ValueChanged<Hit> onPick;
  final ScrollController? controller;
  final int? columns;
  final bool first, search;
  @override
  Widget build(BuildContext context) {
    final count = columns ?? (search ? d.posterColumns : d.columns);
    final space = search ? d.posterGap : d.spacing;
    return GridView.builder(
      controller: controller,
      padding: EdgeInsets.symmetric(
        vertical: search ? space : space * .65,
        horizontal: search ? (d.couch ? 14 : 2) : 0,
      ),
      itemCount: items.length,
      gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
        crossAxisCount: count,
        childAspectRatio: items.firstOrNull?.recorded == true ? 1 : .68,
        crossAxisSpacing: space,
        mainAxisSpacing: search ? space : space * 1.3,
      ),
      itemBuilder: (_, i) =>
          CoverButton(items[i], () => onPick(items[i]), first: first && i == 0),
    );
  }
}

class CoverButton extends StatelessWidget {
  const CoverButton(this.hit, this.onTap, {super.key, this.first = false});
  final Hit hit;
  final VoidCallback onTap;
  final bool first;
  @override
  Widget build(BuildContext context) => Press(
    hit.title,
    onTap,
    LayoutBuilder(
      builder: (c, box) {
        final w = box.maxWidth;
        return Center(
          child: Hero(
            tag: hit.recorded ? 'recording-${hit.id}' : hit.id,
            child: hit.recorded ? Album(hit.id, w) : Jacket(hit.id, w),
          ),
        );
      },
    ),
    radius: 9,
    first: first,
  );
}

void openHit(BuildContext context, Hit h) {
  final nav = context.read<AppNavigation>();
  final dest = switch (h.kind) {
    Kind.book => Destination.detail,
    Kind.audio => Destination.audio,
    Kind.podcast => Destination.podcast,
    Kind.series => Destination.series,
    Kind.author => Destination.author,
    Kind.person => Destination.sceneBio,
    Kind.passage => Destination.scenePassage,
    Kind.note => Destination.editor,
  };
  if (h.kind == Kind.note) nav.data.selected = nav.data.notes[h.id];
  nav.go(dest, id: h.id);
}
