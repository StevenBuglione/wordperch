import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../front/home_page.dart';
import '../front/library_page.dart';
import 'arrival.dart';
import 'arrival_card.dart';

class AddingLibrary extends StatelessWidget {
  const AddingLibrary(this.arrival, {this.scroll, this.size, super.key});
  final Arrival? arrival;
  final ScrollController? scroll;
  final LibrarySize? size;

  @override
  Widget build(BuildContext context) => FrontLibrary(
    scroll: scroll,
    size: size ?? LibrarySize.usual,
    add: () {},
    above: switch (arrival) {
      final now? => Padding(
        padding: const EdgeInsets.only(top: 10, bottom: 12),
        child: ArrivalCard(now),
      ),
      null => null,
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
