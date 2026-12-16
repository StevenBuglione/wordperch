import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'package:web/web.dart' as web;
import 'data/api.dart';
import 'reader/application.dart';

void main() {
  final here = Uri.base;
  final path = here.pathSegments.takeWhile((s) => s != 'reader').join('/');
  final server = Uri.parse('${here.origin}/$path');
  final invitation = invitationFrom(here);
  if (invitation != null) {
    web.window.history.replaceState(
      web.window.history.state,
      '',
      '${here.path}#/',
    );
  }
  runApp(
    ReaderApplication(
      Api(server, client: http.Client()),
      invitation: invitation,
      navigate: (target) => web.window.location.assign(target.toString()),
    ),
  );
}
