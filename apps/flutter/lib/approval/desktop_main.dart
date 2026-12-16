import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';

import 'passage_approval.dart';

/// A new process for one local decision. No arguments, saved session or socket.
/// Closing the window without a decision leaves the response pipe empty.
Future<void> main() async {
  try {
    final input = await stdin
        .transform(utf8.decoder)
        .join()
        .timeout(const Duration(seconds: 5));
    final review = jsonDecode(input) as Map<String, dynamic>;
    final expires = DateTime.fromMillisecondsSinceEpoch(
      (review['expires'] as int) * 1000,
    );
    final account = review['account'] as int;
    final label = review['model'] as String;
    final passage = review['passage'] as String;
    if (account < 1 ||
        label.trim().isEmpty ||
        passage.trim().isEmpty ||
        !DateTime.now().isBefore(expires)) {
      exit(1);
    }
    var complete = false;
    Future<void> decide(bool allow) async {
      if (complete) return;
      complete = true;
      if (allow && DateTime.now().isBefore(expires)) {
        stdout.write('allow-once\n');
        await stdout.flush();
      }
      exit(0);
    }

    Timer(expires.difference(DateTime.now()), () => decide(false));
    runApp(
      MaterialApp(
        theme: ThemeData(brightness: Brightness.dark, fontFamily: 'Inter'),
        debugShowCheckedModeBanner: false,
        home: Scaffold(
          body: PassageApproval(
            label: label,
            passage: passage,
            account: account,
            live: true,
            decide: decide,
          ),
        ),
      ),
    );
  } catch (_) {
    // No request contents in logs, including malformed requests.
    exit(1);
  }
}
