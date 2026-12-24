import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/wp_glyph.dart';
import 'author_page.dart';
import 'books.dart';
import 'pieces.dart';

enum ShelfOrder {
  title('Title'),
  unread('Unread first'),
  short('Shortest first');

  const ShelfOrder(this.label);
  final String label;
}

class LongShelf extends StatefulWidget {
  const LongShelf(
    this.title,
    this.books, {
    this.notes = const {},
    this.wide = false,
    super.key,
  });
  final bool wide;
  final String title;
  final List<FrontBook> books;
  final Map<FrontBook, String> notes;

  @override
  State<LongShelf> createState() => _LongShelfState();
}

class _LongShelfState extends State<LongShelf> {
  ShelfOrder order = ShelfOrder.title;

  List<FrontBook> get _sorted {
    int byTitle(FrontBook a, FrontBook b) =>
        titleOrder(a.title).compareTo(titleOrder(b.title));
    return [...widget.books]..sort(
      (a, b) => switch (order) {
        ShelfOrder.title => byTitle(a, b),
        ShelfOrder.unread => switch (_done(a).compareTo(_done(b))) {
          0 => byTitle(a, b),
          final way => way,
        },
        ShelfOrder.short => a.minutes.compareTo(b.minutes),
      },
    );
  }

  static int _done(FrontBook book) => book.state == Shelved.finished ? 1 : 0;

  @override
  Widget build(BuildContext context) {
    final long = widget.books.length > 12;
    final ways = [
      ShelfOrder.title,
      if (widget.books.any((b) => b.state == Shelved.finished))
        ShelfOrder.unread,
      if (widget.books.every((b) => b.timed)) ShelfOrder.short,
    ];
    return Column(
      children: [
        Heading(
          widget.title,
          trailing: long && ways.length > 1
              ? GlassMenuButton<ShelfOrder>(
                  label: 'Sort, ${order.label}',
                  choose: (next) => setState(() => order = next),
                  items: [
                    for (final way in ways)
                      GlassMenuItem(
                        way,
                        way.label,
                        null,
                        checked: way == order,
                      ),
                  ],
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 3,
                    children: [
                      text(order.label, 15, color: quiet(context)),
                      WpGlyph(
                        Icons.expand_more,
                        size: 17,
                        color: quiet(context),
                      ),
                    ],
                  ),
                )
              : null,
        ),
        TitledGrid(_sorted, notes: widget.notes, wide: widget.wide),
      ],
    );
  }
}
