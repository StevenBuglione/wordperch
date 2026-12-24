import 'dart:math';

class OpeningOrder {
  const OpeningOrder(this.shown, this.waiting);

  factory OpeningOrder.read(String? saved, List<String> all) {
    final known = [
      for (final id in (saved ?? '').split(','))
        if (all.contains(id)) id,
    ];
    return known.isEmpty
        ? const OpeningOrder(null, [])
        : OpeningOrder(
            known.first,
            known.skip(1).toSet().toList(growable: false),
          );
  }

  final String? shown;
  final List<String> waiting;

  String get stored => [?shown, ...waiting].join(',');

  OpeningOrder next(List<String> all, Random random) {
    final last = shown;
    if (last == null) {
      return OpeningOrder(all.first, all.skip(1).toList()..shuffle(random));
    }
    if (waiting.isNotEmpty) {
      return OpeningOrder(waiting.first, waiting.skip(1).toList());
    }
    final again = [...all]..shuffle(random);
    if (again.first == last && again.length > 1) {
      final swap = 1 + random.nextInt(again.length - 1);
      again[0] = again[swap];
      again[swap] = last;
    }
    return OpeningOrder(again.first, again.skip(1).toList());
  }
}
