import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'artwork.dart';
import 'components.dart';
import 'library_session.dart';
import 'shelves.dart';

class CoverGrid extends StatelessWidget {
  const CoverGrid(this.session, this.books, this.open, {super.key});
  final LibrarySession session;
  final List<CatalogBook> books;
  final BookAction open;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    return SliverPadding(
      padding: EdgeInsets.symmetric(horizontal: d.inset),
      sliver: SliverLayoutBuilder(
        builder: (context, box) {
          final width = box.crossAxisExtent;
          final columns = math.max(
            2,
            (width /
                    (d.couch
                        ? 216
                        : d.mobile
                        ? 130
                        : 160))
                .floor(),
          );
          final h = (width - (columns - 1) * 18) / columns / .675;
          return SliverGrid.builder(
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
              crossAxisCount: columns,
              mainAxisSpacing: 23,
              crossAxisSpacing: 18,
              mainAxisExtent: h,
            ),
            itemCount: books.length,
            itemBuilder: (c, i) {
              final b = books[i];
              return Press(
                b.title,
                () => open(b),
                Stack(
                  fit: StackFit.expand,
                  children: [
                    BookCover(session, b, h),
                    if (b.percent > 0 || b.status == 'finished')
                      Positioned(
                        left: 7,
                        right: 7,
                        bottom: 8,
                        child: LinearProgressIndicator(
                          value: b.status == 'finished'
                              ? 1
                              : b.percent.clamp(0, 100) / 100,
                          color: white,
                          backgroundColor: Colors.black54,
                          borderRadius: BorderRadius.circular(8),
                        ),
                      ),
                  ],
                ),
                radius: 9,
              );
            },
          );
        },
      ),
    );
  }
}
