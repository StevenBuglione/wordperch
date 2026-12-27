import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/reader_sheet.dart';
import '../settings/phone_rows.dart';

typedef SheetChoice = ({String label, VoidCallback? run});

Future<T?> showFixedSheet<T>(
  BuildContext context,
  Widget sheet, {
  SheetMotion timing = SheetMotion.panel,
}) => showReaderSheet<T>(
  context: context,
  rounded: true,
  backgroundColor: Tones.of(context).raised,
  constraints: const BoxConstraints(maxWidth: UiSize.sheet),
  timing: timing,
  builder: (_) => sheet,
);

class FixedSheet extends StatefulWidget {
  const FixedSheet(
    this.title,
    this.children, {
    required this.second,
    this.main,
    this.danger,
    this.busy = false,
    super.key,
  });
  final String title;
  final List<Widget> children;
  final SheetChoice second;
  final SheetChoice? main, danger;
  final bool busy;

  @override
  State<FixedSheet> createState() => _FixedSheetState();
}

class _FixedSheetState extends State<FixedSheet> {
  final _scroll = ScrollController();
  bool _more = false;

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  bool _measure(ScrollMetrics metrics) {
    final more = metrics.extentAfter > 1;
    if (more != _more) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) setState(() => _more = more);
      });
    }
    return false;
  }

  Widget _content() => SingleChildScrollView(
    controller: _scroll,
    keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 16),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(widget.title, 23, bold: true, phone: PhoneText.heading),
        ),
        ...widget.children,
      ],
    ),
  );

  Widget _choices() => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 14, UiEdge.page, 12),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.main case final main?) ...[
          FilledButton(
            style: FilledButton.styleFrom(
              minimumSize: const Size(44, 50),
              visualDensity: VisualDensity.standard,
              textStyle: type(17, bold: true),
            ),
            onPressed: widget.busy ? null : main.run,
            child: widget.busy
                ? const SizedBox.square(
                    dimension: 22,
                    child: CircularProgressIndicator.adaptive(),
                  )
                : Text(main.label, textAlign: TextAlign.center),
          ),
          gap(4),
        ],
        if (widget.danger case final danger?)
          TextButton(
            style: TextButton.styleFrom(
              alignment: Alignment.center,
              foregroundColor: Tones.of(context).danger,
            ),
            onPressed: widget.busy ? null : danger.run,
            child: Text(danger.label, textAlign: TextAlign.center),
          ),
        TextButton(
          style: TextButton.styleFrom(alignment: Alignment.center),
          onPressed: widget.second.run,
          child: Text(widget.second.label, textAlign: TextAlign.center),
        ),
      ],
    ),
  );

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom),
    child: SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const Padding(
            padding: EdgeInsets.only(bottom: 12),
            child: SheetGrip(),
          ),
          Flexible(
            child: NotificationListener<ScrollMetricsNotification>(
              onNotification: (found) => _measure(found.metrics),
              child: NotificationListener<ScrollUpdateNotification>(
                onNotification: (found) => _measure(found.metrics),
                child: Scrollbar(
                  controller: _scroll,
                  thumbVisibility: _more,
                  child: _content(),
                ),
              ),
            ),
          ),
          SizedBox(
            height: 1,
            width: double.infinity,
            child: ColoredBox(
              color: Tones.of(context).ink.withValues(alpha: _more ? .18 : 0),
            ),
          ),
          _choices(),
        ],
      ),
    ),
  );
}

class SheetProblem extends StatelessWidget {
  const SheetProblem(this.problem, {super.key});
  final String problem;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 0, 18, 12),
    child: Semantics(
      liveRegion: true,
      child: text(
        problem,
        PhoneType.note,
        color: destructiveTint(context),
        tracking: -.1,
        height: 1.3,
      ),
    ),
  );
}
