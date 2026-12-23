<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

<template>
  <p>{{ drawings.length }}</p>
</template>

<script setup lang="ts">
const drawings = await $fetch("/api/drawings");
</script>
