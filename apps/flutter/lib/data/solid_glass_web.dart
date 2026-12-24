import 'package:web/web.dart' as web;

Future<bool> ask() async =>
    web.window.matchMedia('(prefers-reduced-transparency: reduce)').matches;
