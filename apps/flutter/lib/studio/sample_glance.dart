import 'dart:convert';

import 'package:http/http.dart' as http;

import '../domain/wire_values.dart';

Future<http.Response> sampleGlance(
  Future<http.Response> Function(String path) read,
) async {
  final replies = await Future.wait(
    const [
      'admin/alerts',
      'admin/overview',
      'admin/backups',
      'admin/feedback',
      'admin/readers',
    ].map(read),
  );
  if (replies.first.statusCode != 200) return replies.first;
  final [care, overview, backups, feedback, readers] = [
    for (final reply in replies)
      reply.statusCode == 200
          ? jsonDecode(reply.body) as Json
          : <String, dynamic>{},
  ];
  final now = DateTime.now();
  final saved = items(
    backups,
    'backups',
  ).where((backup) => backup['origin'] != 'before-restore');
  return http.Response.bytes(
    utf8.encode(
      jsonEncode({
        'alerts': care['alerts'],
        'setAside': care['setAside'],
        'messages': items(
          feedback,
          'items',
        ).where((item) => item['state'] == 'new').length,
        'people': overview['readers'] ?? 0,
        'invited': (readers['invited'] as List? ?? const []).length,
        'devices': null,
        'books': overview['books'],
        'musicFolders': null,
        'plugins': overview['plugins'] ?? 0,
        'backups': {
          'running': backups['running'] != null,
          'last': saved.firstOrNull?['at'],
          'next': null,
          'missedNights': 0,
        },
        'clock': {
          'now': now.millisecondsSinceEpoch ~/ 1000,
          'zone': null,
          'offset': now.timeZoneOffset.inSeconds,
        },
      }),
    ),
    200,
    headers: const {'content-type': 'application/json'},
  );
}
