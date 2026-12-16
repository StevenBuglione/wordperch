import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../ui/cover_light.dart';
import 'library_session.dart';

class BookCover extends StatelessWidget {
  const BookCover(this.session, this.book, this.height, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final double height;
  @override
  Widget build(BuildContext context) {
    final width = height * .675;
    final fallback = ToneScope(
      Tones.dark,
      child: Container(
        padding: EdgeInsets.all(width * .09),
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [
              Color.lerp(
                const Color(0xff27333e),
                const Color(0xff744231),
                book.title.codeUnits.fold<int>(0, (n, c) => n + c) % 37 / 36,
              )!,
              const Color(0xff141416),
            ],
          ),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Container(height: 1, color: gold),
            const Spacer(),
            text(book.title, width * .144, book: true, lines: 3),
            gap(9),
            if (book.author != null)
              text(book.author!, width * .083, color: muted, lines: 2),
            const Spacer(),
            Container(width: width * .28, height: 1, color: gold),
          ],
        ),
      ),
    );
    return ExcludeSemantics(
      child: Container(
        width: width,
        height: height,
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(
          color: glass,
          borderRadius: BorderRadius.circular(height * .037),
          boxShadow: const [
            BoxShadow(
              color: Colors.black45,
              offset: Offset(0, 12),
              blurRadius: 22,
            ),
          ],
        ),
        child: FutureBuilder(
          future: session.cover(book.id),
          builder: (c, s) => s.data == null
              ? fallback
              : Image(
                  image: s.data!,
                  fit: BoxFit.cover,
                  excludeFromSemantics: true,
                  errorBuilder: (_, _, _) => fallback,
                ),
        ),
      ),
    );
  }
}

class BookLight extends StatelessWidget {
  const BookLight(
    this.session,
    this.book,
    this.child, {
    super.key,
    this.dim = .32,
  });
  final LibrarySession session;
  final CatalogBook? book;
  final Widget child;
  final double dim;
  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      if (Tones.of(context) != Tones.dark)
        ColoredBox(color: Tones.of(context).canvas)
      else
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: RadialGradient(
              center: Alignment(0, -1.05),
              radius: 1.35,
              colors: [Color(0xff2c2a28), base],
            ),
          ),
        ),
      if (book != null && Tones.of(context) == Tones.dark)
        FutureBuilder(
          key: ValueKey(book!.id),
          future: session.cover(book!.id),
          builder: (c, s) => s.data == null
              ? const SizedBox.shrink()
              : LayoutBuilder(
                  builder: (_, b) =>
                      CoverLight.fromImage(s.data!, b.biggest, dim),
                ),
        ),
      child,
    ],
  );
}
