import 'dart:async';

import 'package:flutter/foundation.dart';

enum HomeState {
  checking,
  fine,
  update,
  busy,
  trouble,
  unreachable,
  fresh;

  bool get looksAtYou => this == trouble || this == unreachable;
  bool get restful => this == checking || this == fine;
}

@immutable
class HomeMoment {
  HomeMoment(DateTime at, this.state, {this.books = true})
    : now = DateTime(
        at.year,
        at.month,
        at.day,
        at.hour,
        at.minute ~/ _step * _step,
      );

  static const _step = 5;

  static DateTime get clock =>
      (Zone.current[HomeMoment] as DateTime Function()?)?.call() ??
      DateTime.now();

  final DateTime now;
  final HomeState state;
  final bool books;

  bool get late => now.hour >= 21 || now.hour < 5;
  bool get asleep => late && state.restful;
  bool get lit => books && state != HomeState.unreachable;

  @override
  bool operator ==(Object other) =>
      other is HomeMoment &&
      other.now == now &&
      other.state == state &&
      other.books == books;

  @override
  int get hashCode => Object.hash(now, state, books);
}
