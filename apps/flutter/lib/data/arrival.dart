import 'package:flutter/foundation.dart';

import 'api/models.g.dart' show Arriving;

@immutable
class Arrival {
  const Arrival(this.state, [this.from = const []]);
  static const loading = Arrival(Arriving.loading);
  static const slow = Arrival(Arriving.slow);

  static Arrival? of(Arriving? state, List<String>? from) =>
      state == null ? null : Arrival(state, from ?? const []);

  final Arriving state;
  final List<String> from;

  bool get isLoading => state == Arriving.loading;

  @override
  bool operator ==(Object other) =>
      other is Arrival && other.state == state && listEquals(other.from, from);

  @override
  int get hashCode => Object.hash(state, Object.hashAll(from));
}
