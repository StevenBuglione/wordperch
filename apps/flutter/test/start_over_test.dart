import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/app_lock.dart';
import 'package:wordperch_playground/data/offline/book_files_host.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/native/start_over.dart';

import 'support/lock.dart';

const _server = 'https://books.example';
const _cookies =
    '[{"name":"wordperch-reader","value":"abc","path":"/","secure":true,"expires":null,"domain":"books.example"}]';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late MemoryVault vault;
  late TestPhone phone;
  late Directory home;
  final requests = <http.Request>[];

  StartOver work({
    Future<http.Response> Function(http.Request)? answer,
    Future<void> Function()? removeSaved,
  }) => StartOver(
    installations: Installations(vault, channel: const MethodChannel('unused')),
    device: phone,
    removeSaved:
        removeSaved ?? () => DeviceFiles(support: Future.value(home)).clear(),
    clearVault: () async => vault.values.clear(),
    connect: () => MockClient((request) async {
      requests.add(request);
      return await answer?.call(request) ?? http.Response('', 204);
    }),
    quiet: () async {},
  );

  setUp(() async {
    requests.clear();
    vault = MemoryVault();
    phone = TestPhone();
    home = await Directory.systemTemp.createTemp('wordperch-start-over');
    addTearDown(() => home.delete(recursive: true));
    vault.values.addAll({
      'last-server': _server,
      _server: _cookies,
      'https://other.example': _cookies,
      AppLockKeeper.storageKey: '{}',
    });
    final files = DeviceFiles(support: Future.value(home));
    await files.put('book-one', '{}');
    await files.put('page-one-1', '{}');
  });

  test('Signs out, removes everything here and keeps the server', () async {
    await work().run();
    expect(requests.single.url.path, endsWith('auth/logout'));
    expect(requests.single.headers['cookie'], contains('abc'));
    expect(Directory('${home.path}/saved').existsSync(), false);
    expect(phone.calls, ['erase']);
    expect(vault.values, {'last-server': _server});
  });

  test('Works with no connection', () async {
    await work(answer: (_) => throw http.ClientException('offline')).run();
    expect(vault.values, {'last-server': _server});
    expect(Directory('${home.path}/saved').existsSync(), false);
  });

  test('The lock stays when the books cannot be removed', () async {
    await expectLater(
      work(removeSaved: () => throw const FileSystemException('busy')).run(),
      throwsA(isA<FileSystemException>()),
    );
    expect(vault.values.containsKey(AppLockKeeper.storageKey), true);
  });
}
