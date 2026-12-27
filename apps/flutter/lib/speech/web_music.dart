import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import 'music_output.dart';

MusicOutput makeMusicOutput() =>
    (Zone.current[MusicOutput] as MusicOutput Function()?)?.call() ??
    WebMusic();

Future<bool?> soundKnown(String type) async =>
    switch (web.HTMLAudioElement().canPlayType(type)) {
      '' => false,
      'probably' when !_overclaims(type) => true,
      _ => null,
    };

bool _overclaims(String type) =>
    type.contains('vorbis') && web.window.navigator.vendor.startsWith('Apple');

OpensSound? get soundOpens => _opens;

Future<bool> _opens(MusicSound sound) async {
  final element = web.HTMLAudioElement(), said = Completer<bool>();
  void tell(bool opens) {
    if (!said.isCompleted) said.complete(opens);
  }

  element
    ..muted = true
    ..preload = 'metadata'
    ..onloadedmetadata = ((web.Event _) => tell(true)).toJS
    ..onerror = ((JSAny? _) => tell(false)).toJS
    ..src = sound.address.toString()
    ..load();
  return said.future
      .timeout(const Duration(seconds: 2))
      .whenComplete(() => _let(element));
}

void _let(web.HTMLAudioElement element) {
  element
    ..onerror = null
    ..removeAttribute('src')
    ..load();
}

class WebMusic implements MusicOutput {
  WebMusic() {
    _element
      ..preload = 'auto'
      ..ontimeupdate = ((web.Event _) => _place()).toJS
      ..ondurationchange = ((web.Event _) => _place()).toJS
      ..onended = ((web.Event _) => _signal(MusicSignal.ended)).toJS
      ..onerror = ((JSAny? _) {
        if (_loaded) _signal(MusicSignal.failed);
      }).toJS
      ..onwaiting = ((web.Event _) => _signal(MusicSignal.waiting)).toJS
      ..onplaying = ((web.Event _) => _signal(MusicSignal.sounding)).toJS;
    adjusts = _adjusts();
  }
  final _element = web.HTMLAudioElement();
  bool _loaded = false;
  @override
  late final bool adjusts;
  @override
  void Function(MusicSignal signal)? onSignal;
  @override
  void Function(double seconds, double? length)? onPlace;
  @override
  void Function(double seconds)? onSeek;

  bool _adjusts() {
    _element.volume = .5;
    final kept = _element.volume == .5;
    _element.volume = 0;
    return kept;
  }

  void _signal(MusicSignal signal) => onSignal?.call(signal);

  void _place() {
    if (!_loaded) return;
    final length = _element.duration;
    onPlace?.call(
      _element.currentTime,
      length.isFinite && length > 0 ? length : null,
    );
  }

  @override
  Future<bool> othersPlaying() async => false;

  @override
  Future<bool> load(MusicSound sound) async {
    _loaded = true;
    _element.src = sound.address.toString();
    return true;
  }

  @override
  void play() => unawaited(
    _element.play().toDart.then(
      (_) {},
      onError: (Object error) {
        if (_loaded && error.toString().contains('NotAllowed')) {
          _signal(MusicSignal.pause);
        }
      },
    ),
  );
  @override
  void pause() => _element.pause();
  @override
  void seek(double seconds) => _element.currentTime = seconds;
  @override
  void volume(double level) => _element.volume = level.clamp(0, 1);
  @override
  void rate(double times) => _element
    ..defaultPlaybackRate = times
    ..playbackRate = times;

  @override
  void clear() {
    _loaded = false;
    _element
      ..pause()
      ..removeAttribute('src')
      ..load();
  }

  @override
  void show(MusicShown? shown) {}

  @override
  void dispose() {
    onSignal = null;
    onPlace = null;
    onSeek = null;
    clear();
  }
}
