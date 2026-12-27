import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../data/api.dart';
import '../../data/films.dart';

class AboutFilm extends StatefulWidget {
  const AboutFilm(this.films, this.work, this.builder, {super.key});
  final Films films;
  final String? work;
  final Widget Function(BuildContext context, VideoWork? found) builder;

  @override
  State<AboutFilm> createState() => _AboutFilmState();
}

class _AboutFilmState extends State<AboutFilm> {
  VideoWork? _found;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  @override
  void didUpdateWidget(AboutFilm old) {
    super.didUpdateWidget(old);
    if (old.work != widget.work) unawaited(_load());
  }

  Future<void> _load() async {
    final work = widget.work;
    if (work == null) return;
    try {
      final found = await widget.films.about(work);
      if (mounted && widget.work == work) setState(() => _found = found);
    } on ApiFailure catch (_) {}
  }

  @override
  Widget build(BuildContext context) =>
      widget.builder(context, _found?.card.work == widget.work ? _found : null);
}
