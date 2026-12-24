import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../front/home_page.dart';
import '../front/library_page.dart';
import 'arrival.dart';
import 'arrival_card.dart';

class AddingLibrary extends StatefulWidget {
  const AddingLibrary(this.arrival, {this.scroll, this.size, super.key});
  final Arrival? arrival;
  final ScrollController? scroll;
  final LibrarySize? size;

  @override
  State<AddingLibrary> createState() => _AddingLibraryState();
}

class _AddingLibraryState extends State<AddingLibrary> {
  Arrival? _away;

  void _putAway(Arrival arrival) => setState(() => _away = arrival);

  @override
  Widget build(BuildContext context) => FrontLibrary(
    scroll: widget.scroll,
    size: widget.size ?? LibrarySize.usual,
    add: () {},
    above: switch (widget.arrival) {
      final now? when now != _away => Semantics(
        onDismiss: () => _putAway(now),
        child: Dismissible(
          key: ValueKey(now.file),
          direction: DismissDirection.endToStart,
          onDismissed: (_) => _putAway(now),
          child: Padding(
            padding: const EdgeInsets.only(top: 10, bottom: 12),
            child: ArrivalCard(now),
          ),
        ),
      ),
      _ => null,
    },
  );
}

class SaidPage extends StatelessWidget {
  const SaidPage(this.title, this.all, {super.key});
  final String title;
  final List<Arrival> all;

  @override
  Widget build(BuildContext context) => Material(
    color: Tones.of(context).canvas,
    child: ListView(
      padding: const EdgeInsets.only(top: 74, bottom: 40),
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 0, 20, 14),
          child: text(title, 22, weight: FontWeight.w700, tracking: -.55),
        ),
        for (final one in all)
          Padding(
            padding: const EdgeInsets.only(bottom: 14),
            child: ArrivalCard(one),
          ),
      ],
    ),
  );
}
