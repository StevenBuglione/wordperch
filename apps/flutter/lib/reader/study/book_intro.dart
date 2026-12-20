import 'package:flutter/material.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../components.dart';
import '../library_session.dart';

class StudyBookIntro extends StatelessWidget {
  const StudyBookIntro(
    this.session,
    this.book, {
    this.caption,
    this.action,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String? caption;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    final height = display.landscapeTablet
        ? (display.h * .26).clamp(164.0, 240.0)
        : display.portraitTablet
        ? (display.h * .218).clamp(162.0, 280.0)
        : (display.h * .162).clamp(96.0, 164.0);
    return Padding(
      padding: EdgeInsets.symmetric(vertical: display.short ? 2 : 10),
      child: Column(
        children: [
          BookCover(session, book, height, lifted: true),
          gap(display.short ? 6 : 16),
          Semantics(
            header: true,
            child: text(
              book.title,
              display.short ? 22 : 25,
              align: TextAlign.center,
              lines: 3,
              bold: true,
              tracking: -.8,
            ),
          ),
          if (caption != null) ...[
            gap(6),
            text(caption!, 16, align: TextAlign.center, color: muted),
          ],
          if (action != null) ...[gap(display.short ? 10 : 18), action!],
        ],
      ),
    );
  }
}

class StudySpread extends StatelessWidget {
  const StudySpread(this.intro, this.details, {super.key});
  final Widget intro, details;

  @override
  Widget build(BuildContext context) => Center(
    child: ConstrainedBox(
      constraints: BoxConstraints(
        maxWidth: 924,
        minHeight: (displayOf(context).h * .62).clamp(400, 640),
      ),
      child: Row(
        children: [
          Expanded(child: intro),
          gap(58),
          Expanded(child: details),
        ],
      ),
    ),
  );
}
