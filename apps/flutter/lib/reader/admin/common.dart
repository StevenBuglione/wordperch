import 'dart:async';
import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/fresh.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'decision.dart';

export '../../data/api.dart';
export '../../data/discovery.dart' show items;
export '../../kit.dart';
export '../components.dart';
export 'owner_form.dart';

String timeAt(BuildContext context, int seconds) =>
    MaterialLocalizations.of(context).formatTimeOfDay(
      TimeOfDay.fromDateTime(
        DateTime.fromMillisecondsSinceEpoch(seconds * 1000),
      ),
    );

String? dateAt(BuildContext context, int? seconds) {
  if (seconds == null) return null;
  final at = DateTime.fromMillisecondsSinceEpoch(seconds * 1000).toLocal();
  final local = MaterialLocalizations.of(context);
  final time = timeAt(context, seconds);
  final now = DateTime.now();
  if (DateUtils.isSameDay(at, now)) {
    return '${context.words.adminHomeToday}, $time';
  }
  final near =
      at.year == now.year || at.difference(now).abs() < const Duration(days: 7);
  final day = near ? local.formatShortMonthDay(at) : local.formatShortDate(at);
  return '$day, $time';
}

Widget empty(String message) => Builder(
  builder: (context) => displayOf(context).readerChrome
      ? panel([text(message, PhoneType.row, color: muted)])
      : Text(message),
);

String listText(Object? value) => (value as List? ?? []).join(', ');
List<String> splitWords(String input) => input
    .split(RegExp(r'[,\n]'))
    .map((s) => s.trim())
    .where((s) => s.isNotEmpty)
    .toSet()
    .toList();

Widget section(String name, [String? detail]) => Builder(
  builder: (context) {
    final phone = displayOf(context).readerChrome;
    final pad = phone ? 20.0 : 0.0;
    return Padding(
      padding: EdgeInsets.fromLTRB(pad, phone ? 16 : 24, pad, phone ? 8 : 10),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            child: phone
                ? text(
                    name,
                    PhoneType.heading,
                    weight: FontWeight.w500,
                    tracking: -.2,
                    color: muted,
                  )
                : text(name, 20, bold: true),
          ),
          if (detail != null) ...[
            gap(phone ? 3 : 5),
            if (phone)
              text(
                detail,
                PhoneType.note,
                color: muted,
                tracking: -.1,
                height: 1.25,
              )
            else
              Text(detail, style: const TextStyle(color: muted)),
          ],
        ],
      ),
    );
  },
);

Widget actions(List<Widget> children) => Builder(
  builder: (context) => Wrap(
    spacing: displayOf(context).readerChrome ? 22 : 10,
    runSpacing: 6,
    crossAxisAlignment: WrapCrossAlignment.center,
    children: children,
  ),
);

Widget panel(List<Widget> children) => Builder(
  builder: (context) {
    final phone = displayOf(context).readerChrome;
    return Padding(
      padding: const EdgeInsets.only(bottom: 14),
      child: Material(
        color: phone ? preferenceSurface(context) : glass,
        borderRadius: BorderRadius.circular(phone ? 24 : 20),
        clipBehavior: Clip.antiAlias,
        child: Padding(
          padding: phone
              ? const EdgeInsets.fromLTRB(20, 14, 18, 14)
              : const EdgeInsets.all(18),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            spacing: phone ? 4 : 0,
            children: children,
          ),
        ),
      ),
    );
  },
);

class OwnerToggle extends StatelessWidget {
  const OwnerToggle({
    required this.title,
    required this.value,
    required this.onChanged,
    this.subtitle,
    super.key,
  });
  final String title;
  final String? subtitle;
  final bool value;
  final ValueChanged<bool>? onChanged;
  @override
  Widget build(BuildContext context) {
    if (displayOf(context).readerChrome) {
      return PhoneToggle(
        title,
        value,
        onChanged,
        subtitle: subtitle,
        inset: false,
      );
    }
    return SwitchListTile(
      contentPadding: EdgeInsets.zero,
      title: Text(title),
      subtitle: subtitle == null ? null : Text(subtitle!),
      value: value,
      onChanged: onChanged,
    );
  }
}

ButtonStyle? destructiveStyle(BuildContext context) =>
    displayOf(context).readerChrome
    ? TextButton.styleFrom(foregroundColor: Tones.of(context).danger)
    : null;

Future<bool> confirm(
  BuildContext context,
  Worded title,
  Worded body,
  Worded yes, {
  bool destructive = false,
}) async =>
    await ownerDecision(context, title, body, yes, destructive: destructive) ??
    false;

class OwnerExpired extends Notification {
  const OwnerExpired();
}

class OwnerSection extends StatefulWidget {
  const OwnerSection(
    this.api,
    this.operation,
    this.builder, {
    super.key,
    this.poll,
    this.pollWhile,
    this.idle,
    this.path = const {},
    this.waiting,
  });
  final Api api;
  final Operation operation;
  final Map<String, String> path;
  final Widget? waiting;
  final Widget Function(BuildContext c, Json data, OwnerSectionState page)
  builder;
  final Duration? poll, idle;
  final bool Function(Json data)? pollWhile;
  @override
  State<OwnerSection> createState() => OwnerSectionState();
}

class OwnerSectionState extends State<OwnerSection>
    with KeepsFresh<OwnerSection> {
  Api get api => widget.api;
  Timer? _timer;
  Json? data;
  Retold? failureSaid;
  String? get failure => failureSaid?.call(shownWords);
  bool busy = false;
  int _request = 0;
  @override
  void initState() {
    super.initState();
    unawaited(reload());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Future<void> look() => reload();

  Future<void> reload() async {
    if (!mounted || busy) return;
    _timer?.cancel();
    final turn = ++_request;
    try {
      final result = await api.get(widget.operation, path: widget.path);
      if (mounted && turn == _request) {
        final same = failure == null && jsonEncode(data) == jsonEncode(result);
        if (!same) {
          setState(() {
            data = result;
            failureSaid = null;
          });
        }
      }
    } on Object catch (e) {
      if (mounted && turn == _request) {
        setState(() {
          failureSaid = (_) => humanError(e);
          if (e is ApiFailure && (e.signedOut || e.status == 403)) data = null;
        });
        if (e is ApiFailure && e.code == 'owner_required') {
          const OwnerExpired().dispatch(context);
        }
      }
    }
    if (!mounted || turn != _request) return;
    final wait =
        failure == null &&
            data != null &&
            (widget.pollWhile?.call(data!) ?? true)
        ? widget.poll
        : widget.idle;
    if (wait != null) _timer = Timer(wait, reload);
  }

  Future<bool> change(Future<void> Function() work) async {
    if (!mounted || busy) return false;
    _timer?.cancel();
    _request++;
    setState(() {
      busy = true;
      failureSaid = null;
    });
    try {
      await work();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
      return false;
    } finally {
      if (mounted) {
        setState(() => busy = false);
        await reload();
      }
    }
    return true;
  }

  Future<bool> send(
    Operation op, {
    String? id,
    Json? body,
    Map<String, String>? path,
  }) => change(() async {
    await api.call(
      op,
      path: path ?? (id != null ? {'id': id} : {}),
      body: body,
    );
  });
  @override
  Widget build(BuildContext context) {
    if (data == null) {
      return failure == null
          ? widget.waiting ??
                const Center(child: CircularProgressIndicator.adaptive())
          : Notice(failure!, retry: reload);
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (failure != null) Text(failure!),
        if (busy) const LinearProgressIndicator(),
        AbsorbPointer(
          absorbing: busy,
          child: Semantics(
            container: true,
            explicitChildNodes: true,
            child: widget.builder(context, data!, this),
          ),
        ),
      ],
    );
  }
}
