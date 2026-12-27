import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/arrival.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import 'ai_offer.dart';
import 'batch.dart';
import 'card.dart';
import 'desk.dart';

class ArrivalsAbove extends StatefulWidget {
  const ArrivalsAbove(this.desk, this.cards, {super.key});
  final AddingDesk desk;
  final List<ArrivalGroup> cards;

  @override
  State<ArrivalsAbove> createState() => _ArrivalsAboveState();
}

class _ArrivalsAboveState extends State<ArrivalsAbove> {
  late final AppLifecycleListener life;

  @override
  void initState() {
    super.initState();
    life = AppLifecycleListener(onResume: widget.desk.queue.hurry);
  }

  @override
  void dispose() {
    life.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 12,
    children: [
      for (final card in widget.cards.reversed)
        _Swiped(
          () => unawaited(widget.desk.queue.putAway(card.id)),
          stop: card.stoppable || card.single && card.items.single.retry
              ? (
                  stopLabel(context.words, card),
                  () => widget.desk.stop(card.items),
                )
              : null,
          key: ValueKey(card.id),
          child: card.single
              ? ArrivalCard(widget.desk, card.items.single)
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: 12,
                  children: [
                    BatchCard(widget.desk, card),
                    if (widget.desk.queue.offer == card.id)
                      AiOfferPanel(widget.desk, books: card.offersAi),
                  ],
                ),
        ),
    ],
  );
}

class _Swiped extends StatefulWidget {
  const _Swiped(this.gone, {required this.child, this.stop, super.key});
  final VoidCallback gone;
  final (String, VoidCallback)? stop;
  final Widget child;

  @override
  State<_Swiped> createState() => _SwipedState();
}

class _SwipedState extends State<_Swiped> {
  bool gone = false;

  void _leave() {
    if (gone) return;
    setState(() => gone = true);
    widget.gone();
  }

  @override
  Widget build(BuildContext context) => gone
      ? const SizedBox.shrink()
      : Semantics(
          customSemanticsActions: {
            if (widget.stop case (final label, final stop))
              CustomSemanticsAction(label: label): stop,
            CustomSemanticsAction(label: context.words.addingPutAway): _leave,
          },
          child: Dismissible(
            key: widget.key!,
            direction: DismissDirection.endToStart,
            resizeDuration: motion(context, 300),
            onDismissed: (_) => _leave(),
            child: widget.child,
          ),
        );
}
