import 'package:flutter/foundation.dart';

import 'api/models.g.dart' show Arriving;

@immutable
class Arrival {
  const Arrival(
    this.state, {
    this.from = const [],
    this.silentForAWhile = false,
  });
  static const loading = Arrival(Arriving.loading);
  static const slow = Arrival(Arriving.slow);

  static Arrival? of(Arriving? state, List<String>? from, bool? silent) =>
      state == null
      ? null
      : Arrival(
          state,
          from: from ?? const [],
          silentForAWhile: silent ?? false,
        );

  final Arriving state;
  final List<String> from;
  final bool silentForAWhile;

  bool get isLoading => state == Arriving.loading;

  @override
  bool operator ==(Object other) =>
      other is Arrival &&
      other.state == state &&
      other.silentForAWhile == silentForAWhile &&
      listEquals(other.from, from);

  @override
  int get hashCode => Object.hash(state, silentForAWhile, Object.hashAll(from));
}
