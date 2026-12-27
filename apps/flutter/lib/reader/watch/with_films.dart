import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../data/films.dart';

class WithFilms extends StatefulWidget {
  const WithFilms(this.films, this.builder, {super.key});
  final Films films;
  final WidgetBuilder builder;

  @override
  State<WithFilms> createState() => _WithFilmsState();
}

class _WithFilmsState extends State<WithFilms> {
  @override
  void initState() {
    super.initState();
    unawaited(widget.films.look());
  }

  @override
  void didUpdateWidget(WithFilms old) {
    super.didUpdateWidget(old);
    unawaited(widget.films.look());
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.films,
    builder: (context, _) => widget.builder(context),
  );
}
