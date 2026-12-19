import 'package:flutter/material.dart';
import '../data/catalog.dart';
import 'artwork.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listen_passage.dart';

class ListeningStage extends StatelessWidget {
  const ListeningStage(this.session, this.book, this.player, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      if (box.maxHeight < 175) return ListenPassage(player, false);
      final landscape =
          box.maxWidth > 730 &&
          MediaQuery.orientationOf(context) == Orientation.landscape;
      final height = (box.maxHeight * (landscape ? .78 : .54)).clamp(
        78.0,
        landscape
            ? 398.0
            : box.maxWidth > 580
            ? 408.0
            : 312.0,
      );
      final art = Hero(
        tag: ('listening', book.id),
        child: BookCover(session, book, height, lifted: true),
      );
      final passage = Expanded(
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16),
          child: ListenPassage(player, false),
        ),
      );
      if (landscape) {
        return Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 960),
            child: Row(spacing: 42, children: [art, passage]),
          ),
        );
      }
      return Column(
        spacing: 18,
        children: [const SizedBox(height: 2), art, passage],
      );
    },
  );
}
