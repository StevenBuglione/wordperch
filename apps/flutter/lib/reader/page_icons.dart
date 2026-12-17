import 'package:flutter/material.dart';
import '../ui/wp_glyph.dart';
import '../kit.dart';

/// The reading controls use the same synchronous paths as the review.
enum PageIcon {
  bookOpen(Icons.menu_book),
  server(Icons.dns_outlined),
  backSentence(Icons.replay),
  aheadSentence(Icons.redo),
  type(Icons.text_fields),
  list(Icons.list),
  mic(Icons.mic),
  audioLines(Icons.graphic_eq),
  ellipsis(Icons.more_horiz),
  messageCircle(Icons.chat_bubble_outline),
  sparkles(Icons.auto_awesome_outlined),
  search(Icons.search),
  chevronLeft(Icons.chevron_left),
  bookmark(Icons.bookmark_border);

  const PageIcon(this.icon);
  final IconData icon;
  Widget glyph(Color ink, {double size = 21}) =>
      WpGlyph(icon, color: ink, size: size);
}

Widget pageButton(
  String label,
  PageIcon icon,
  VoidCallback onPressed, {
  Color tint = Colors.white,
}) => Press(
  label,
  onPressed,
  SizedBox.square(dimension: 44, child: Center(child: icon.glyph(tint))),
);
