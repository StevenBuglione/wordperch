import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'exchange.dart';

/// The shared display uses the remote's directional focus, without a text field.
class TvBookPicker extends StatelessWidget {
  const TvBookPicker({
    super.key,
    required this.display,
    required this.booksInOrder,
    required this.selected,
    required this.label,
    required this.choose,
    required this.pick,
    required this.apply,
    required this.limit,
  });

  final Display display;
  final List<int> booksInOrder;
  final Set<int> selected;
  final String label;
  final ValueChanged<ReadingScope> choose;
  final ValueChanged<int> pick;
  final VoidCallback apply;
  final String Function(int) limit;

  @override
  Widget build(BuildContext context) {
    final data = context.read<AppNavigation>().data;
    final scale = MediaQuery.textScalerOf(context);
    return Material(
      color: base,
      child: Stack(
        fit: StackFit.expand,
        children: [
          Light(data.book, dim: .57),
          Padding(
            padding: EdgeInsets.fromLTRB(
              display.side + 30,
              display.top,
              display.side + 30,
              display.bottom,
            ),
            child: Column(
              children: [
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 28),
                  child: Row(
                    children: [
                      Expanded(
                        child: text('Choose books', 60, book: true, lines: 1),
                      ),
                      Expanded(
                        flex: 3,
                        child: FittedBox(
                          alignment: Alignment.centerRight,
                          fit: BoxFit.scaleDown,
                          child: Row(
                            children: [
                              action(
                                'No book',
                                Icons.chat_bubble_outline,
                                () => choose(const ReadingScope.free()),
                                tv: true,
                              ),
                              gap(20),
                              action(
                                'My library',
                                Icons.library_books_outlined,
                                () => choose(const ReadingScope.all()),
                                tv: true,
                                first: true,
                              ),
                              gap(20),
                              action(label, Icons.menu_book, apply, tv: true),
                              gap(20),
                              action(
                                'Cancel',
                                Icons.close,
                                () => Navigator.pop(context),
                                tv: true,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
                Expanded(
                  child: GridView.builder(
                    padding: const EdgeInsets.all(12),
                    itemCount: booksInOrder.length,
                    gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                      crossAxisCount: 6,
                      mainAxisSpacing: 18,
                      crossAxisSpacing: 12,
                      mainAxisExtent:
                          325 + scale.scale(24) * 1.26 + scale.scale(21) * 1.26,
                    ),
                    itemBuilder: (_, index) {
                      final id = booksInOrder[index];
                      return _Choice(
                        id,
                        selected.contains(id),
                        limit(id),
                        () => pick(id),
                      );
                    },
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Choice extends StatelessWidget {
  const _Choice(this.id, this.selected, this.limit, this.pick);
  final int id;
  final bool selected;
  final String limit;
  final VoidCallback pick;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: selected,
    child: Press(
      books[id].title,
      pick,
      Container(
        padding: const EdgeInsets.symmetric(vertical: 18, horizontal: 10),
        decoration: BoxDecoration(
          color: selected ? const Color(0x11ffffff) : null,
          borderRadius: BorderRadius.circular(18),
        ),
        child: Column(
          children: [
            Stack(
              children: [
                Jacket(id, 184),
                if (selected)
                  const Positioned(
                    right: 7,
                    top: 7,
                    child: CircleAvatar(
                      radius: 19,
                      backgroundColor: gold,
                      child: WpGlyph(Icons.check, size: 24, color: base),
                    ),
                  ),
              ],
            ),
            gap(18),
            text(books[id].title, 24, color: selected ? gold : white, lines: 1),
            text(limit, 21, color: muted, lines: 1),
          ],
        ),
      ),
      radius: 18,
    ),
  );
}
