<script lang='ts'>
  import Button from '@/components/UI/Button.svelte'
  import { gameAdd } from '@/store/gameAdd'
</script>
<div class='mt-4 flex items-center justify-between gap-2 px-2'>
  <div class='pl-2 text-(body text-primary) font-bold'>ゲーム一覧</div>
  <Button text='ゲームを追加' leftIcon='i-material-symbols-add-rounded' onclick={() => gameAdd.set({})} />
</div>
