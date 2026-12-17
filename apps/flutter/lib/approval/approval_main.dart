import 'dart:js_interop';
import 'package:flutter/material.dart';
import 'package:web/web.dart' as web;
import 'passage_approval.dart';

@JS('wpReview')
external _Review? get _review;

extension type _Review(JSObject _) implements JSObject {
  external String get model;
  external String get passage;
  external bool get live;
  external String get requester;
  external void decide(bool allow);
  external set ready(bool value);
}

void main() {
  final window = web.window;
  if (window.location.href != 'https://review.wordperch.invalid/' ||
      window != window.top ||
      window.opener != null) {
    return;
  }
  final review = _review;
  if (review == null) return;
  runApp(
    MaterialApp(
      theme: ThemeData(brightness: Brightness.dark, fontFamily: 'Inter'),
      debugShowCheckedModeBanner: false,
      home: Scaffold(
        body: PassageApproval(
          label: review.model,
          passage: review.passage,
          target: review.requester,
          live: review.live,
          decide: (allow) => review.decide(allow),
        ),
      ),
    ),
  );
  WidgetsBinding.instance.addPostFrameCallback((_) {
    web.document.getElementById('splash')?.remove();
    review.ready = true;
  });
}
