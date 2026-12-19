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
    final height = (display.h * .162).clamp(96.0, 164.0);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: Column(
        children: [
          BookCover(session, book, height, lifted: true),
          gap(16),
          Semantics(
            header: true,
            child: text(
              book.title,
              25,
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
          if (action != null) ...[gap(18), action!],
        ],
      ),
    );
  }
}
