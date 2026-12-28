import 'dart:convert';

import 'package:http/http.dart' as http;

import 'films.dart';

class ArrivingFilms {
  final server = FilmServer();
  final works = [for (var i = 1; i <= 24; i++) 'reel$i'];

  static String title(String work) => 'Reel ${work.substring(4)}';

  Future<http.Response?> answer(http.BaseRequest request) async {
    final path = request.url.path;
    if (!path.endsWith('/me/video') && !path.endsWith('/display/video')) {
      return server.answer(request);
    }
    return http.Response.bytes(
      utf8.encode(
        jsonEncode({
          'films': true,
          'series': false,
          'works': [
            for (final work in works)
              {...server.card('lamp'), 'work': work, 'title': title(work)},
          ],
        }),
      ),
      200,
      headers: {'content-type': 'application/json'},
    );
  }
}
