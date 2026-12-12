# Delayed responses

Follow the upload scenario in [pieces.test.ts](../../../../web/tests/pieces.test.ts). Give each test its own
`FakeApi`. Hold the first save with a route and a promise, wait for the request, type a newer value, then release
the response. Wait for the page to show an effect of applying the response, such as the uploaded filename in
the linked test. Check that the input still holds the edit, then blur and poll the fake API until it records
that value.
A stale response may overwrite the edit or leave the field looking correct while the server keeps the old value.

Exercise a failed save separately and check the visible error and recovery. Use events and retrying assertions
instead of sleeps. Confirm real persistence against the running stack when the issue requires it.
