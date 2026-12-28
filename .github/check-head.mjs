import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

// A veto after policy evaluation. This cannot decide risk or authorize a merge.
export function checkHead(pr, checks, head, review) {
  if (!['required', 'none'].includes(review)) throw Error('Unknown policy verdict');
  if (pr.headRefOid !== head || pr.state !== 'OPEN' || pr.isDraft || pr.baseRefName !== 'main')
    throw Error('Expected a ready PR to main at the reviewed commit');

  const required = checks.check_runs.filter((run) => run.name === 'Required checks' && run.app.id === 15368);
  if (
    checks.total_count !== checks.check_runs.length ||
    required.length !== 1 ||
    required[0].head_sha !== head ||
    required[0].conclusion !== 'success'
  )
    throw Error('Required checks missing, ambiguous or unsuccessful');

  if (pr.reviewThreads.pageInfo.hasNextPage || pr.reviewThreads.nodes.some((t) => !t.isResolved))
    throw Error('Unresolved or unread review threads');
  if (pr.reviews.pageInfo.hasNextPage) throw Error('Incomplete review history');
  const reviews = pr.reviews.nodes;
  if (
    !reviews.some(
      (r) =>
        ((r.author?.__typename === 'Bot' && r.author.login === 'alekece-worker') ||
          (r.author?.__typename === 'User' && r.author.login === 'alekece')) &&
        r.state === 'COMMENTED' &&
        r.commit?.oid === head &&
        r.body.trimEnd().endsWith(`<!-- review-skill sha=${head} -->`),
    )
  )
    throw Error('Missing independent review of this commit');

  const decision = reviews.findLast(
    (r) =>
      r.author?.__typename === 'User' &&
      r.author.login === 'alekece' &&
      ['APPROVED', 'CHANGES_REQUESTED', 'DISMISSED'].includes(r.state),
  );
  if (decision?.state === 'CHANGES_REQUESTED') throw Error('Changes requested');
  if (
    review === 'required' &&
    (decision?.state !== 'APPROVED' ||
      decision.commit?.oid !== head ||
      !pr.author ||
      pr.author.login === 'alekece')
  )
    throw Error('Missing maintainer approval of this commit');
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [, , number, head, review] = process.argv;
  if (!/^\d+$/.test(number) || !/^[0-9a-f]{40}$/.test(head))
    throw Error('Expected PR number, full commit SHA and policy verdict (required or none)');
  const api = (...args) => JSON.parse(execFileSync('gh', ['api', ...args], { encoding: 'utf8' }));
  const checks = api(
    `repos/alekece/acebau-aio/commits/${head}/check-runs?check_name=Required%20checks&per_page=100`,
  );
  const result = api(
    'graphql',
    '-F',
    `number=${number}`,
    '-f',
    `query=query($number: Int!) {
    repository(owner: "alekece", name: "acebau-aio") {
      pullRequest(number: $number) {
        headRefOid baseRefName state isDraft author { login }
        reviews(first: 100) {
          pageInfo { hasNextPage }
          nodes { state author { __typename login } commit { oid } body }
        }
        reviewThreads(first: 100) { pageInfo { hasNextPage } nodes { isResolved } }
      }
    }
  }`,
  );
  checkHead(result.data.repository.pullRequest, checks, head, review);
  console.log(`Checks and reviews match ${head}. Policy and branch rules still apply.`);
}
