import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'catalog_index.dart';

extension BrowseLayout on Display {
  int get columns => couch || w >= 1300
      ? 7
      : short || wide
      ? 6
      : w >= 520
      ? 4
      : 3;
  double get spacing => couch
      ? 33
      : split
      ? 24
      : 14;
  double get gutter => couch
      ? 108
      : short
      ? 70
      : split
      ? 64
      : 20;
  // Home and Library include the hardware inset in their shelf margins.
  // The Search page follows the detail header inset instead.
  double get shelfInset =>
      side +
      (couch
          ? 20
          : wide
          ? (w < 1200 ? 38 : 64)
          : split
          ? 44
          : short
          ? 8
          : 20);
  double get shelfGap => couch
      ? 30
      : split
      ? 24
      : 16;
  double get printedWidth => couch
      ? 178
      : wide
      ? (h > 850 ? 161 : 137)
      : split
      ? 144
      : 112;
  int get posterColumns => couch
      ? 5
      : wide
      ? 7
      : short || split
      ? 5
      : w < 600
      ? 3
      : 4;
  double get posterGap => couch
      ? 26
      : w < 600
      ? 11
      : 16;
  double get titleSize => couch
      ? 58
      : short
      ? 28
      : 36;
  double get meta => couch
      ? 27
      : split
      ? 18
      : 15;
  double get sectionSize => couch
      ? 38
      : split
      ? 28
      : 23;
}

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
