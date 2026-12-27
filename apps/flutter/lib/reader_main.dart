import 'dart:async';

import 'package:flutter/services.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:web/web.dart' as web;

import 'data/agent_link.dart';
import 'data/api.dart';
import 'data/built_from.dart';
import 'data/device_screen.dart';
import 'data/location.dart';
import 'data/reader_link.dart';
import 'data/reading_settings.dart';
import 'data/this_device.dart';
import 'data/web_history.dart';
import 'data/web_letters.dart';
import 'data/web_look.dart';
import 'data/web_opening.dart';
import 'data/web_typing.dart';
import 'domain/ai_account.dart';
import 'domain/setup_plan.dart';
import 'reader/application.dart';
import 'reader/awake.dart';
import 'reader/device_style.dart';
import 'reader/diagnostics/start.dart';
import 'reader/letters_shown.dart';
import 'reader/page_title.dart';
import 'ui/left_text.dart';
import 'ui/screen_kind.dart'
    if (dart.library.js_interop) 'ui/screen_kind_web.dart';
import 'ui/steady_semantics.dart';

Future<void> main() => startReader();

Future<void> startReader({Widget Function(Widget)? wrap}) async {
  web.document.documentElement?.setAttribute('data-code', builtFrom);
  final here = Uri.base;
  final history = WebHistory(tabTitle);
  final path = here.pathSegments.takeWhile((s) => s != 'reader').join('/');
  final server = Uri.parse('${here.origin}/$path');
  final invitation = invitationFrom(here);
  final setupCode = setupLinkCode(here.toString());
  const pending = 'wordperch.pair.pending';
  final link = PairLink(
    read: () => web.window.localStorage.getItem(pending),
    write: (v) => v == null
        ? web.window.localStorage.removeItem(pending)
        : web.window.localStorage.setItem(pending, v),
    clock: () => DateTime.now().millisecondsSinceEpoch ~/ 1000,
  );
  const waiting = 'wordperch.agent.pending';
  final agents = AgentLink(
    PairLink(
      read: () => web.window.localStorage.getItem(waiting),
      write: (v) => v == null
          ? web.window.localStorage.removeItem(waiting)
          : web.window.localStorage.setItem(waiting, v),
      clock: () => DateTime.now().millisecondsSinceEpoch ~/ 1000,
    ),
  );
  final asking = Uri.tryParse(here.fragment)?.path == '/agent';
  final letsIn = agents.receive(here.toString());
  final result = here.queryParameters['signin'];
  final scan = here.queryParameters['pair'];
  final terms =
      here.queryParameters['terms'] == 'openrouter' &&
      scan == null &&
      invitation == null;
  final hasProviderLink =
      here.queryParameters.containsKey('connect') ||
      here.queryParameters.containsKey('handoff');
  SignInLink? pendingSignIn = invitation == null && scan == null && !terms
      ? SignInLink.read(here)
      : null;
  SignInLink? takeHandoff() {
    final link = pendingSignIn;
    pendingSignIn = null;
    return link;
  }

  final review = link.receive(invitation == null ? scan : null);
  if (invitation != null ||
      scan != null ||
      result != null ||
      setupCode != null ||
      asking ||
      terms ||
      hasProviderLink) {
    web.window.history.replaceState(
      web.window.history.state,
      '',
      review
          ? '${here.path}#/settings/devices'
          : pendingSignIn != null
          ? '${here.path}#/settings/intelligence'
          : invitation == null && scan == null && !asking
          ? '${here.path}${ReaderLocation.parse(here.fragment).public.hash}'
          : '${here.path}#/',
    );
  }
  SteadyBinding.ensureInitialized();
  handOverTyping(takeLeftText);
  if (!browserPhone) unawaited(BrowserContextMenu.disableContextMenu());
  final reports = watchThisDevice();
  final style = DeviceStyle(await ReadingSettings.open(null));
  void look() => wearLook(style.settings.appearance.key);
  look();
  style.addListener(look);
  final reader = ReaderApplication(
    Api(
      server,
      client: http.Client(),
      device: thisDevice(tv: false),
      watch: reports,
    ),
    style: style,
    history: history,
    signInCode: result,
    setupCode: setupCode,
    takePair: review ? link.take : null,
    takeAgent: letsIn ? agents.take : null,
    takeHandoff: takeHandoff,
    startPath: review
        ? const ['settings', 'devices']
        : pendingSignIn != null
        ? const ['settings', 'intelligence']
        : terms
        ? const ['settings', 'openrouter']
        : invitation == null && !asking
        ? ReaderLocation.parse(here.fragment).parts
        : const [],
    invitation: invitation,
    wearPage: wearPage,
    systemBlur: systemBlursTop(),
    opening: WebOpening.find(),
    navigate: (target) => web.window.location.assign(target.toString()),
  );
  runApp(
    AwakeScope(screen: DeviceScreen(), child: wrap?.call(reader) ?? reader),
  );
  unawaited(bringLateLetters(openingFinished));
}
