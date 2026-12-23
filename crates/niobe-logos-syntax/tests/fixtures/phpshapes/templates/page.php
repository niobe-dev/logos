<?php
// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

function title(string $page): string
{
    return ucfirst($page);
}
?>
<html>
<body>
<h1><?= title('home') ?></h1>
<?php function footer(): string { return 'end'; } ?>
</body>
</html>
