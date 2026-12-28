@TestOn('browser')
library;

import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/speech/dictation.dart';
import 'package:wordperch_playground/speech/online.dart';
import 'package:wordperch_playground/speech/web_speaker.dart';

void _run(String code) =>
    globalContext.callMethod<JSAny?>('eval'.toJS, code.toJS);

String _said() =>
    globalContext.callMethod<JSString>('eval'.toJS, 'said.join()'.toJS).toDart;

void main() {
  setUp(() {
    _run('''
      window.said = []; window.offered = [];
      Object.defineProperty(window, 'SpeechSynthesisUtterance', {
        configurable: true, value: class { constructor(text) { this.text = text } }});
      Object.defineProperty(window, 'speechSynthesis', {configurable: true, value: {
        speaking: true,
        getVoices() { return offered },
        cancel() {},
        speak(v) { said.push(v.voice ? v.voice.name : 'browser'); setTimeout(() => v.onend(new Event('end'))) },
      }});
      window.webkitSpeechRecognition = window.SpeechRecognition = class {
        start() { said.push('microphone'); setTimeout(() => this.onend(new Event('end'))) }
        stop() {} abort() {}
      };
      window.voice = (name, local, first) => ({name, voiceURI: name, localService: local, default: !!first,
        lang: navigator.language});
    ''');
  });
  tearDown(() => OnlineSpeech.asks = null);

  Future<bool> speak(
    WebSpeaker speaker, [
    String? voice,
    bool device = false,
  ]) => speaker.speak('Hello', 1, voice, (_, _) {}, deviceOnly: device);

  test(
    'the device reads although the browser prefers an online voice',
    () async {
      _run("offered = [voice('Cloud', false, true), voice('Nora', true)]");
      final speaker = WebSpeaker()..mayGoOnline = () => fail('nobody is asked');
      expect(await speak(speaker), isTrue);
      expect(_said(), 'Nora');
      expect(speaker.online('Cloud'), isTrue);
      expect(speaker.online('Nora'), isFalse);
    },
  );

  test('an online voice reads only after a yes', () async {
    _run("offered = [voice('Cloud', false, true)]");
    var answer = OnlineAnswer.no;
    final speaker = WebSpeaker()..mayGoOnline = () async => answer;
    expect(await speak(speaker, 'Cloud'), isFalse);
    expect(await speak(speaker), isFalse);
    answer = OnlineAnswer.private;
    expect(await speak(speaker), isFalse);
    speaker.mayGoOnline = () async => throw StateError('no connection');
    expect(await speak(speaker), isFalse);
    expect(_said(), '');
    speaker.mayGoOnline = () async => OnlineAnswer.yes;
    expect(await speak(speaker, 'Cloud'), isTrue);
    expect(_said(), 'Cloud');
    expect(await speak(speaker, null, true), isFalse);
  });

  test('without a yes the device reads for the chosen online voice', () async {
    _run("offered = [voice('Cloud', false), voice('Nora', true)]");
    final speaker = WebSpeaker()
      ..mayGoOnline = () async => OnlineAnswer.private;
    expect(await speak(speaker, 'Cloud'), isTrue);
    expect(await speak(speaker, 'Cloud', true), isTrue);
    expect(_said(), 'Nora,Nora');
  });

  test('voices that arrive late are waited for', () async {
    final speaker = WebSpeaker()..mayGoOnline = () => fail('nobody is asked');
    final spoken = speak(speaker);
    await Future<void>.delayed(const Duration(milliseconds: 50));
    _run("offered = [voice('Nora', true)]");
    expect(await spoken, isTrue);
    expect(_said(), 'Nora');
  });

  test('stopping while the question is open says nothing later', () async {
    _run("offered = [voice('Cloud', false)]");
    late final WebSpeaker speaker;
    speaker = WebSpeaker()
      ..mayGoOnline = () async {
        speaker.stop();
        return OnlineAnswer.yes;
      };
    expect(await speak(speaker), isFalse);
    expect(_said(), '');
  });

  test('dictation opens the microphone only after a yes', () async {
    expect(await Dictation().listen(), isNull);
    OnlineSpeech.asks = (use) async => use != OnlineUse.dictation;
    expect(await Dictation().listen(), isNull);
    expect(_said(), '');
    OnlineSpeech.asks = (use) async => use == OnlineUse.dictation;
    await Dictation().listen();
    expect(_said(), 'microphone');
  });
}
