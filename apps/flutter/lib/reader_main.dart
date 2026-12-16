import 'data/reading_settings.dart';
import 'reader/device_style.dart';
import 'data/location.dart';
import 'data/web_history.dart';
import 'data/reader_link.dart';
import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'package:web/web.dart' as web;
import 'data/api.dart';
import 'reader/application.dart';

Future<void> main() async {
  final here = Uri.base;
  final history = WebHistory();
  final path = here.pathSegments.takeWhile((s) => s != 'reader').join('/');
  final server = Uri.parse('${here.origin}/$path');
  final invitation = invitationFrom(here);
  const pending = 'wordperch.pair.pending';
  final link = PairLink(
    read: () => web.window.localStorage.getItem(pending),
    write: (v) => v == null
        ? web.window.localStorage.removeItem(pending)
        : web.window.localStorage.setItem(pending, v),
    clock: () => DateTime.now().millisecondsSinceEpoch ~/ 1000,
  );
  final result = here.queryParameters['signin'];
  final scan = here.queryParameters['pair'];
  final terms =
      here.queryParameters['terms'] == 'openrouter' &&
      scan == null &&
      invitation == null;
  final review = link.receive(invitation == null ? scan : null);
  if (invitation != null || scan != null || result != null || terms) {
    web.window.history.replaceState(
      web.window.history.state,
      '',
      review
          ? '${here.path}#/settings/devices'
          : invitation == null && scan == null
          ? '${here.path}${ReaderLocation.parse(here.fragment).public.hash}'
          : '${here.path}#/',
    );
  }
  WidgetsFlutterBinding.ensureInitialized();
  final style = DeviceStyle(await ReadingSettings.open(null));
  runApp(
    ReaderApplication(
      Api(server, client: http.Client()),
      style: style,
      history: history,
      signInCode: result,
      takePair: review ? link.take : null,
      startPath: review
          ? const ["settings", "devices"]
          : terms
          ? const ["settings", "openrouter"]
          : invitation == null
          ? ReaderLocation.parse(here.fragment).parts
          : const [],
      invitation: invitation,
      navigate: (target) => web.window.location.assign(target.toString()),
    ),
  );
}
