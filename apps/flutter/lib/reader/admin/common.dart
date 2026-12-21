import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoColors;
import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../kit.dart';
import '../components.dart';
import '../settings/phone_rows.dart';
import 'decision.dart';

export '../../data/api.dart';
export '../../data/discovery.dart' show items;
export '../../kit.dart';
export '../components.dart';
export 'owner_form.dart';

String dateAt(int? s) => s == null
    ? '—'
    : DateTime.fromMillisecondsSinceEpoch(
        s * 1000,
      ).toLocal().toString().substring(0, 16);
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
      padding: EdgeInsets.fromLTRB(pad, phone ? 14 : 24, pad, 10),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            header: true,
            child: phone
                ? text(
                    name,
                    20,
                    weight: FontWeight.w600,
                    tracking: -.34,
                    color: muted,
                  )
                : text(name, 20, bold: true),
          ),
          if (detail != null) ...[
            gap(5),
            if (phone)
              text(detail, 17.5, color: muted, tracking: -.18)
            else
              Text(detail, style: const TextStyle(color: muted)),
          ],
        ],
      ),
    );
  },
);

Widget actions(List<Widget> children) => Wrap(
  spacing: 10,
  runSpacing: 6,
  crossAxisAlignment: WrapCrossAlignment.center,
  children: children,
);

Widget panel(List<Widget> children) => Builder(
  builder: (context) {
    final phone = displayOf(context).readerChrome;
    return Padding(
      padding: const EdgeInsets.only(bottom: 14),
      child: Material(
        color: phone ? Tones.of(context).raised : glass,
        borderRadius: BorderRadius.circular(phone ? 24 : 20),
        clipBehavior: Clip.antiAlias,
        child: Padding(
          padding: const EdgeInsets.all(18),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            spacing: phone ? 6 : 0,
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
    ? TextButton.styleFrom(
        foregroundColor: CupertinoColors.systemRed.resolveFrom(context),
      )
    : null;

Future<bool> confirm(
  BuildContext context,
  String title,
  String body,
  String yes, {
  bool destructive = false,
}) async =>
    await ownerDecision(context, title, body, yes, destructive: destructive) ??
    false;

class OwnerSection extends StatefulWidget {
  const OwnerSection(
    this.api,
    this.operation,
    this.builder, {
    super.key,
    this.poll,
    this.pollWhile,
  });
  final Api api;
  final Operation operation;
  final Widget Function(BuildContext c, Json data, OwnerSectionState page)
  builder;
  final Duration? poll;
  final bool Function(Json data)? pollWhile;
  @override
  State<OwnerSection> createState() => OwnerSectionState();
}

class OwnerSectionState extends State<OwnerSection> {
  Api get api => widget.api;
  Timer? _timer;
  Json? data;
  String? failure;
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

  Future<void> reload() async {
    if (!mounted || busy) return;
    _timer?.cancel();
    final turn = ++_request;
    try {
      final result = await api.get(widget.operation);
      if (mounted && turn == _request) {
        setState(() {
          data = result;
          failure = null;
        });
      }
    } on Object catch (e) {
      if (mounted && turn == _request) {
        setState(() {
          failure = humanError(e);
          if (e is ApiFailure && (e.signedOut || e.status == 403)) data = null;
        });
      }
    }
    if (mounted &&
        turn == _request &&
        widget.poll != null &&
        failure == null &&
        (widget.pollWhile?.call(data!) ?? true)) {
      _timer = Timer(widget.poll!, reload);
    }
  }

  Future<bool> change(Future<void> Function() work) async {
    if (!mounted || busy) return false;
    _timer?.cancel();
    _request++;
    setState(() {
      busy = true;
      failure = null;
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
          ? const Center(child: CircularProgressIndicator.adaptive())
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
