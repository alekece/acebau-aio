import assert from 'node:assert/strict';
import test from 'node:test';
import { checkHead } from './check-head.mjs';

const head = 'a'.repeat(40);
const run = { name: 'Required checks', app: { id: 15368 }, head_sha: head, conclusion: 'success' };
const checks = { total_count: 1, check_runs: [run] };
const review = {
  author: { __typename: 'Bot', login: 'alekece-worker' },
  state: 'COMMENTED',
  commit: { oid: head },
  body: `<!-- review-skill sha=${head} -->`,
};
const approval = {
  author: { __typename: 'User', login: 'alekece' },
  state: 'APPROVED',
  commit: { oid: head },
};
const page = (...nodes) => ({ nodes, pageInfo: { hasNextPage: false } });
const pr = {
  state: 'OPEN',
  isDraft: false,
  baseRefName: 'main',
  headRefOid: head,
  author: review.author,
  reviews: page(review, approval),
  reviewThreads: page({ isResolved: true }),
};

test('both policy outcomes require independent review, only one needs a maintainer', () => {
  checkHead(pr, checks, head, 'required');
  const ordinary = { ...pr, reviews: page(review) };
  checkHead(ordinary, checks, head, 'none');
  assert.throws(() => checkHead(ordinary, checks, head, 'required'), /maintainer/);
  assert.throws(() => checkHead(pr, checks, head, 'unknown'), /policy/);
});

test('failed, pending, skipped, stale or unrelated CI blocks even with approval', () => {
  for (const change of [
    { conclusion: 'failure' },
    { conclusion: null },
    { conclusion: 'skipped' },
    { head_sha: 'old' },
    { app: { id: 1 } },
  ]) {
    const ci = { ...checks, check_runs: [{ ...run, ...change }] };
    assert.throws(() => checkHead(pr, ci, head, 'required'), /Required checks/);
  }
});

test('an unresolved thread or incomplete history blocks an ordinary PR', () => {
  for (const reviewThreads of [page({ isResolved: false }), { pageInfo: { hasNextPage: true } }])
    assert.throws(() => checkHead({ ...pr, reviewThreads }, checks, head, 'none'), /threads/);
});

test('a later push invalidates both kinds of review', () => {
  const stale = { oid: 'old' };
  const verify = (...reviews) => checkHead({ ...pr, reviews: page(...reviews) }, checks, head, 'required');
  assert.throws(() => verify(review, { ...approval, commit: stale }), /maintainer/);
  assert.throws(() => verify({ ...review, commit: stale }, approval), /independent/);
  assert.throws(() => verify({ ...review, author: { login: 'someone' } }, approval), /independent/);
  assert.throws(
    () => verify(review, approval, { ...approval, state: 'CHANGES_REQUESTED' }),
    /Changes requested/,
  );
  assert.throws(() => checkHead({ ...pr, headRefOid: 'new' }, checks, head, 'required'), /reviewed commit/);
});
